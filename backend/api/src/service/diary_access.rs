//! Who may open another collector's published diary: the collector
//! themselves, an accepted friend (when shared with friends), or a member
//! sharing their radar within 1 km (when shown on the radar). Each diary is
//! shown to friends and on the radar separately (`share-<diary id>`).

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
    perDiary: bool,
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
        if self.perDiary {
            return sharedReaderId(self.share.getDiaryId());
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
    if let Some(diaryIdText) = publicIdText.strip_prefix(SHARED_PREFIX) {
        return openSharedDiary(appState, viewer, parseIdentifier(diaryIdText)?).await;
    }
    openOwnersDiary(appState, viewer, parseIdentifier(publicIdText)?).await
}

/// The diary an owner shared most recently, addressed by the owner's id.
async fn openOwnersDiary(appState: &AppState, viewer: &Member, publicId: Uuid) -> ApiResult<OpenedDiary> {
    let collectors = CollectorRepository::new(appState.getDatabasePool());
    let owner = collectors.findByPublicId(publicId).await?.ok_or(ApiError::reportMissing(ErrorMessage::CollectorNotFound))?;
    let friendship = findFriendship(appState, viewer.getUserId(), owner.getUserId()).await?;
    let unavailable = ApiError::reportMissing(ErrorMessage::PublicDiaryUnavailable);
    let share = ShareRepository::new(appState.getDatabasePool()).findActiveShare(owner.getUserId()).await?.ok_or(unavailable)?;
    let openedDiary = OpenedDiary { owner, share, friendship, browse: false, perDiary: false };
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
    Ok(OpenedDiary { owner, share, friendship, browse: true, perDiary: false })
}

const SHARED_PREFIX: &str = "share-";

/// The reader id of one diary shown to friends or on the radar.
pub fn sharedReaderId(diaryId: Uuid) -> String {
    format!("{SHARED_PREFIX}{diaryId}")
}

async fn openSharedDiary(appState: &AppState, viewer: &Member, diaryId: Uuid) -> ApiResult<OpenedDiary> {
    let unavailable = || ApiError::reportMissing(ErrorMessage::PublicDiaryUnavailable);
    let shares = ShareRepository::new(appState.getDatabasePool());
    let (owner, share) = shares.findSharedDiary(diaryId).await?.ok_or_else(unavailable)?;
    let friendship = findFriendship(appState, viewer.getUserId(), owner.getUserId()).await?;
    let openedDiary = OpenedDiary { owner, share, friendship, browse: false, perDiary: true };
    if !mayView(appState, viewer, &openedDiary).await? {
        return Err(unavailable());
    }
    Ok(openedDiary)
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
