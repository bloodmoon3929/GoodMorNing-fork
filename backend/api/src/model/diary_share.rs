use uuid::Uuid;

use crate::model::DiarySnapshot;

/// A diary's current publication (`diary_shares` with a snapshot).
#[derive(Clone, Debug)]
pub struct DiaryShare {
    diaryId: Uuid,
    revision: Uuid,
    toFriends: bool,
    onRadar: bool,
    snapshot: DiarySnapshot,
}

impl DiaryShare {
    pub fn new(diaryId: Uuid, revision: Uuid, (toFriends, onRadar): (bool, bool), snapshot: DiarySnapshot) -> Self {
        Self { diaryId, revision, toFriends, onRadar, snapshot }
    }

    pub fn getDiaryId(&self) -> Uuid {
        self.diaryId
    }

    pub fn getRevision(&self) -> Uuid {
        self.revision
    }

    pub fn isSharedWithFriends(&self) -> bool {
        self.toFriends
    }

    pub fn isOnRadar(&self) -> bool {
        self.onRadar
    }

    pub fn getSnapshot(&self) -> &DiarySnapshot {
        &self.snapshot
    }
}
