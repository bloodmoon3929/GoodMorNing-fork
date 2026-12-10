//! Friends and their conversations: requests (20 a day), answers, the
//! friend list, and messages (50 per page, 15 a minute, client ids so a
//! retry is harmless, optional question about a goods in the published page).

use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::constant::{ErrorMessage, FriendshipStatus, RelationState, ResponseField, SocialField, SocialLimit};
use crate::error::{ApiError, ApiResult};
use crate::model::{FriendRecord, Friendship, Member, OutgoingMessage};
use crate::repository::{FriendshipRepository, ShareRepository};
use crate::service::collector_presenter::{presentFriend, presentFriendDiaries, presentMessage};
use crate::service::diary_access::{openPublicDiary, parseIdentifier};
use crate::state::AppState;

pub struct FriendService<'state> {
    appState: &'state AppState,
    member: &'state Member,
}

impl<'state> FriendService<'state> {
    pub fn new(appState: &'state AppState, member: &'state Member) -> Self {
        Self { appState, member }
    }

    /// `{id, state}`. Only collectors whose diary the caller may open can be
    /// asked; an existing request or friendship is returned unchanged.
    pub async fn requestFriend(&self, publicIdText: &str) -> ApiResult<Value> {
        let openedDiary = openPublicDiary(self.appState, self.member, publicIdText).await?;
        let otherUser = openedDiary.getOwner().getUserId();
        if otherUser == self.getUserId() {
            return Err(ApiError::rejectInput(ErrorMessage::SelfFriendRequest));
        }
        let friendship = match openedDiary.getFriendship() {
            Some(friendship) => friendship.clone(),
            None => self.createRequest(otherUser).await?,
        };
        if friendship.hasStatus(FriendshipStatus::Closed) {
            return Err(ApiError::reportConflict(ErrorMessage::FriendRequestClosed));
        }
        let state = friendship.describeStateFor(self.getUserId());
        Ok(json!({ ResponseField::Identifier.getText(): friendship.getFriendshipId().to_string(), ResponseField::State.getText(): state.getText() }))
    }

    async fn createRequest(&self, otherUser: Uuid) -> ApiResult<Friendship> {
        let recentRequests = self.friendships().countRecentRequests(self.getUserId()).await?;
        if recentRequests >= SocialLimit::FriendRequestsPerDay.getValue() {
            return Err(ApiError::throttle(ErrorMessage::FriendRequestLimit));
        }
        self.friendships().insertRequest(self.getUserId(), otherUser).await?;
        let created = self.friendships().findBetween(self.getUserId(), otherUser).await?;
        created.ok_or_else(ApiError::reportFailure)
    }

    /// `[{id, name, thread, state, published, diaries}]`, most recently
    /// changed first. `diaries` lists what an accepted friend shows friends.
    pub async fn listFriends(&self) -> ApiResult<Value> {
        let friends = self.friendships().listFriends(self.getUserId()).await?;
        let accepted: Vec<Uuid> = friends.iter()
            .filter(|friend| friend.getFriendship().hasStatus(FriendshipStatus::Accepted))
            .map(|friend| friend.getFriend().getUserId())
            .collect();
        let diaries = ShareRepository::new(self.appState.getDatabasePool()).listFriendDiaries(&accepted).await?;
        Ok(Value::Array(friends.iter().map(|friend| self.presentWithDiaries(friend, &diaries)).collect()))
    }

    fn presentWithDiaries(&self, friend: &FriendRecord, diaries: &[(Uuid, Uuid, String)]) -> Value {
        let ownerId = friend.getFriend().getUserId();
        let shown: Vec<(Uuid, String)> = diaries.iter()
            .filter(|(owner, _, _)| *owner == ownerId)
            .map(|(_, diaryId, title)| (*diaryId, title.clone()))
            .collect();
        let mut card = presentFriend(friend, self.getUserId());
        if let Some(fields) = card.as_object_mut() {
            fields.insert("diaries".to_owned(), presentFriendDiaries(&shown));
        }
        card
    }

    /// Accepts a request sent to the caller, or closes the friendship.
    pub async fn respondToFriend(&self, threadText: &str, accept: bool) -> ApiResult<Value> {
        let friendshipId = parseIdentifier(threadText)?;
        if !self.friendships().answerFriendship(friendshipId, self.getUserId(), accept).await? {
            return Err(ApiError::reportMissing(ErrorMessage::FriendRequestMissing));
        }
        let state = [RelationState::Closed, RelationState::Accepted][usize::from(accept)];
        Ok(json!({ ResponseField::State.getText(): state.getText() }))
    }

    /// `{has_more, messages}`: up to 50 messages, oldest first, before
    /// `before` (a message id) when given.
    pub async fn listMessages(&self, threadText: &str, before: Option<&str>) -> ApiResult<Value> {
        let friendship = self.findActiveThread(threadText).await?;
        let cursor = self.findCursor(friendship.getFriendshipId(), before).await?;
        let pageSize = SocialLimit::MessagesPerPage.getValue();
        let mut messages = self.friendships().listMessages(friendship.getFriendshipId(), cursor, pageSize + 1).await?;
        let hasMore = messages.len() > SocialLimit::MessagesPerPage.getCount();
        messages.truncate(SocialLimit::MessagesPerPage.getCount());
        let presented: Vec<Value> = messages.iter().rev().map(|message| presentMessage(message, self.getUserId())).collect();
        Ok(json!({ SocialField::HasMore.getText(): hasMore, SocialField::Messages.getText(): presented }))
    }

    async fn findCursor(&self, friendshipId: Uuid, before: Option<&str>) -> ApiResult<Option<(DateTime<Utc>, Uuid)>> {
        let beforeId = match before {
            Some(beforeText) => parseIdentifier(beforeText)?,
            None => return Ok(None),
        };
        let cursor = self.friendships().findMessageCursor(friendshipId, beforeId).await?;
        cursor.map(Some).ok_or(ApiError::reportMissing(ErrorMessage::EarlierMessageMissing))
    }

    /// `{sent: true}`, also for a retry of an already stored message.
    pub async fn sendMessage(&self, threadText: &str, message: &OutgoingMessage) -> ApiResult<Value> {
        let friendship = self.findActiveThread(threadText).await?;
        let messageKey = (message.getMessageId(), friendship.getFriendshipId(), self.getUserId());
        if self.friendships().hasSentMessage(messageKey.0, messageKey.1, messageKey.2).await? {
            return Ok(presentSent());
        }
        let goodsTitle = self.findAskedGoods(&friendship, message).await?;
        let recentMessages = self.friendships().countRecentMessages(messageKey.1, messageKey.2).await?;
        if recentMessages >= SocialLimit::MessagesPerMinute.getValue() {
            return Err(ApiError::throttle(ErrorMessage::MessageRateLimit));
        }
        if !self.friendships().insertMessage(messageKey, message.getText(), goodsTitle.as_deref()).await? {
            return Err(ApiError::reportConflict(ErrorMessage::MessageIdentifierTaken));
        }
        Ok(presentSent())
    }

    /// The goods title of the friend's published row `goods_slot`, checked
    /// against the publication revision the app saw.
    async fn findAskedGoods(&self, friendship: &Friendship, message: &OutgoingMessage) -> ApiResult<Option<String>> {
        let goodsSlot = match message.getGoodsSlot() {
            Some(goodsSlot) => goodsSlot,
            None => return Ok(None),
        };
        let friendId = friendship.getOtherUser(self.getUserId());
        let share = ShareRepository::new(self.appState.getDatabasePool()).findActiveShare(friendId).await?;
        let sameRevision = share.as_ref().filter(|share| Some(share.getRevision()) == message.getPublication());
        let row = sameRevision.and_then(|share| share.getSnapshot().getRows().get(goodsSlot as usize).cloned());
        let row = row.ok_or(ApiError::reportConflict(ErrorMessage::PublicationChanged))?;
        let goodsTitle = row.getGoodsTitle().ok_or(ApiError::rejectInput(ErrorMessage::LinkedGoodsMissing))?;
        Ok(Some(goodsTitle.to_owned()))
    }

    async fn findActiveThread(&self, threadText: &str) -> ApiResult<Friendship> {
        let friendshipId = parseIdentifier(threadText)?;
        let friendship = self.friendships().findActiveThread(friendshipId, self.getUserId()).await?;
        friendship.ok_or(ApiError::reportMissing(ErrorMessage::FriendThreadOnly))
    }

    fn getUserId(&self) -> Uuid {
        self.member.getUserId()
    }

    fn friendships(&self) -> FriendshipRepository<'state> {
        FriendshipRepository::new(self.appState.getDatabasePool())
    }
}

fn presentSent() -> Value {
    json!({ SocialField::Sent.getText(): true })
}
