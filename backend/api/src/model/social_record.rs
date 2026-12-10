//! Rows the collectors screens list: guestbook notes, visits, friends and
//! messages.

use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::model::{Collector, Friendship};

#[derive(Clone, Debug)]
pub struct GuestbookEntry {
    visitorPublicId: Uuid,
    visitorName: String,
    note: String,
    ownNote: bool,
    diaryTitle: String,
}

impl GuestbookEntry {
    pub fn new((visitorPublicId, visitorName): (Uuid, String), note: String, ownNote: bool, diaryTitle: String) -> Self {
        Self { visitorPublicId, visitorName, note, ownNote, diaryTitle }
    }

    pub fn getVisitorPublicId(&self) -> Uuid {
        self.visitorPublicId
    }

    pub fn getVisitorName(&self) -> &str {
        &self.visitorName
    }

    pub fn getNote(&self) -> &str {
        &self.note
    }

    pub fn isOwnNote(&self) -> bool {
        self.ownNote
    }

    pub fn getDiaryTitle(&self) -> &str {
        &self.diaryTitle
    }
}

/// A diary the caller visited, with what is needed to tell whether it is
/// still available to them.
#[derive(Clone, Debug)]
pub struct VisitRecord {
    owner: Collector,
    visitedAt: DateTime<Utc>,
    title: Option<String>,
    sharedWithFriend: bool,
    onRadar: bool,
    browseDiary: Option<Uuid>,
    diaryId: Option<Uuid>,
}

impl VisitRecord {
    pub fn new(owner: Collector, visitedAt: DateTime<Utc>, title: Option<String>, (sharedWithFriend, onRadar, browseDiary): (bool, bool, Option<Uuid>)) -> Self {
        Self { owner, visitedAt, title, sharedWithFriend, onRadar, browseDiary, diaryId: None }
    }

    /// The visited diary, for linking to it while it is shared.
    pub fn withDiary(mut self, diaryId: Uuid) -> Self {
        self.diaryId = Some(diaryId);
        self
    }

    /// The visited diary while it is shown to friends or on the radar.
    pub fn getSharedDiary(&self) -> Option<Uuid> {
        self.diaryId.filter(|_| self.sharedWithFriend || self.onRadar)
    }

    pub fn getOwner(&self) -> &Collector {
        &self.owner
    }

    pub fn getVisitedAt(&self) -> DateTime<Utc> {
        self.visitedAt
    }

    pub fn getTitle(&self) -> Option<&str> {
        self.title.as_deref()
    }

    pub fn getBrowseDiary(&self) -> Option<Uuid> {
        self.browseDiary
    }

    pub fn isAvailable(&self, onRadarNearby: bool) -> bool {
        self.browseDiary.is_some() || self.sharedWithFriend || (self.onRadar && onRadarNearby)
    }
}

/// A friendship as listed for one member: the other collector and whether
/// they currently publish a diary.
#[derive(Clone, Debug)]
pub struct FriendRecord {
    friend: Collector,
    friendship: Friendship,
    published: bool,
    browseDiary: Option<Uuid>,
}

impl FriendRecord {
    pub fn new(friend: Collector, friendship: Friendship, published: bool, browseDiary: Option<Uuid>) -> Self {
        Self { friend, friendship, published, browseDiary }
    }

    pub fn getFriend(&self) -> &Collector {
        &self.friend
    }

    pub fn getFriendship(&self) -> &Friendship {
        &self.friendship
    }

    pub fn getBrowseDiary(&self) -> Option<Uuid> {
        self.browseDiary
    }

    pub fn isPublished(&self) -> bool {
        self.published || self.browseDiary.is_some()
    }
}

#[derive(Clone, Debug)]
pub struct ChatMessage {
    messageId: Uuid,
    senderId: Uuid,
    text: String,
    goodsTitle: Option<String>,
    sentAt: DateTime<Utc>,
}

impl ChatMessage {
    pub fn new(messageId: Uuid, senderId: Uuid, text: String, goodsTitle: Option<String>, sentAt: DateTime<Utc>) -> Self {
        Self { messageId, senderId, text, goodsTitle, sentAt }
    }

    pub fn getMessageId(&self) -> Uuid {
        self.messageId
    }

    pub fn getSenderId(&self) -> Uuid {
        self.senderId
    }

    pub fn getText(&self) -> &str {
        &self.text
    }

    pub fn getGoodsTitle(&self) -> Option<&str> {
        self.goodsTitle.as_deref()
    }

    pub fn getSentAt(&self) -> DateTime<Utc> {
        self.sentAt
    }
}

/// A new message as the app sent it, already checked.
#[derive(Clone, Debug)]
pub struct OutgoingMessage {
    messageId: Uuid,
    text: String,
    goodsSlot: Option<i64>,
    publication: Option<Uuid>,
}

impl OutgoingMessage {
    pub fn new(messageId: Uuid, text: String, goodsSlot: Option<i64>, publication: Option<Uuid>) -> Self {
        Self { messageId, text, goodsSlot, publication }
    }

    pub fn getMessageId(&self) -> Uuid {
        self.messageId
    }

    pub fn getText(&self) -> &str {
        &self.text
    }

    pub fn getGoodsSlot(&self) -> Option<i64> {
        self.goodsSlot
    }

    pub fn getPublication(&self) -> Option<Uuid> {
        self.publication
    }
}
