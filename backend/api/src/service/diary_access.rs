//! Who may open another collector's published diary: the collector
//! themselves, an accepted friend (when shared with friends), or a member
//! sharing their radar within 1 km (when shown on the radar).

use uuid::Uuid;

use crate::constant::{ErrorMessage, FriendshipStatus};
use crate::error::{ApiError, ApiResult};
use crate::model::{Collector, DiaryShare, Friendship, Member};
use crate::repository::{CollectorRepository, FriendshipRepository, ShareRepository};
use crate::service::radar_service::RadarService;
use crate::state::AppState;

/// A published diary the caller may see, with the relation between them.
pub struct OpenedDiary {
    owner: Collector,
    share: DiaryShare,
    friendship: Option<Friendship>,
    browse: bool,
}

impl OpenedDiary {
    pub fn getOwner(&self) -> &Collector {
        &self.owner
    }

    pub fn getShare(&self) -> &DiaryShare {
        &self.share
    }

    pub fn getGuestbookScope(&self) -> (Uuid, bool) {
        (self.share.getDiaryId(), self.browse)
    }

    pub fn getReaderId(&self) -> String {
        if self.browse {
            return browseReaderId(self.share.getDiaryId());
        }
        self.owner.getPublicId().to_string()
    }

    pub fn getFriendship(&self) -> Option<&Friendship> {
        self.friendship.as_ref()
    }
}

/// 422 for a malformed id, 404 `수집가를 찾을 수 없어요.` for an unknown
/// collector, 404 `현재 볼 수 있는 공개 다이어리가 없어요.` when not visible.
pub async fn openPublicDiary(appState: &AppState, viewer: &Member, publicIdText: &str) -> ApiResult<OpenedDiary> {
    if let Some(diaryIdText) = publicIdText.strip_prefix("browse-") {
        return openBrowseDiary(appState, viewer, parseIdentifier(diaryIdText)?).await;
    }
    let publicId = parseIdentifier(publicIdText)?;
    let collectors = CollectorRepository::new(appState.getDatabasePool());
    let owner = collectors.findByPublicId(publicId).await?.ok_or(ApiError::reportMissing(ErrorMessage::CollectorNotFound))?;
    let friendship = findFriendship(appState, viewer.getUserId(), owner.getUserId()).await?;
    let unavailable = ApiError::reportMissing(ErrorMessage::PublicDiaryUnavailable);
    let share = ShareRepository::new(appState.getDatabasePool()).findActiveShare(owner.getUserId()).await?.ok_or(unavailable)?;
    let openedDiary = OpenedDiary { owner, share, friendship, browse: false };
    if !mayView(appState, viewer, &openedDiary).await? {
        return Err(ApiError::reportMissing(ErrorMessage::PublicDiaryUnavailable));
    }
    Ok(openedDiary)
}

pub fn browseReaderId(diaryId: Uuid) -> String {
    format!("browse-{diaryId}")
}

async fn openBrowseDiary(appState: &AppState, viewer: &Member, diaryId: Uuid) -> ApiResult<OpenedDiary> {
    let unavailable = ApiError::reportMissing(ErrorMessage::PublicDiaryUnavailable);
    let shares = ShareRepository::new(appState.getDatabasePool());
    let (owner, share) = shares.findBrowseShare(diaryId).await?.ok_or(unavailable)?;
    let friendship = findFriendship(appState, viewer.getUserId(), owner.getUserId()).await?;
    Ok(OpenedDiary { owner, share, friendship, browse: true })
}

/// A UUID from a path or query value; anything else is 422.
pub fn parseIdentifier(identifierText: &str) -> ApiResult<Uuid> {
    Uuid::parse_str(identifierText).map_err(|_| ApiError::rejectInput(ErrorMessage::FormInvalid))
}

async fn findFriendship(appState: &AppState, viewerId: Uuid, ownerId: Uuid) -> ApiResult<Option<Friendship>> {
    if viewerId == ownerId {
        return Ok(None);
    }
    Ok(FriendshipRepository::new(appState.getDatabasePool()).findBetween(viewerId, ownerId).await?)
}

async fn mayView(appState: &AppState, viewer: &Member, openedDiary: &OpenedDiary) -> ApiResult<bool> {
    if openedDiary.owner.getUserId() == viewer.getUserId() {
        return Ok(true);
    }
    let isFriend = openedDiary.friendship.as_ref().is_some_and(|friendship| friendship.hasStatus(FriendshipStatus::Accepted));
    if isFriend && openedDiary.share.isSharedWithFriends() {
        return Ok(true);
    }
    if !openedDiary.share.isOnRadar() {
        return Ok(false);
    }
    let visibleUsers = RadarService::new(appState, viewer).listVisibleUsers().await?;
    Ok(visibleUsers.contains(&openedDiary.owner.getUserId()))
}
