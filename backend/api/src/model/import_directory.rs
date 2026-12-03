//! What the legacy import has already placed in the v2 database, so later
//! tables can point at it: owner strings → users, legacy member ids,
//! diaries, stickers and friendships.

use std::collections::{HashMap, HashSet};

use uuid::Uuid;

use crate::model::BookReference;

#[derive(Clone, Debug, Default)]
pub struct ImportDirectory {
    ownerUsers: HashMap<String, Uuid>,
    memberUsers: HashMap<Uuid, Uuid>,
    usedUserIds: HashSet<Uuid>,
    firstDiaries: HashMap<Uuid, Uuid>,
    bookOwners: HashMap<Uuid, Uuid>,
    sharedDiaries: HashMap<Uuid, Uuid>,
    stickerIds: HashSet<String>,
    friendshipIds: HashSet<Uuid>,
}

impl ImportDirectory {
    /// The v2 id for an owner: the legacy id when still free, else a new one.
    pub fn claimUserId(&mut self, preferredId: Option<Uuid>) -> Uuid {
        let userId = preferredId.filter(|candidate| !self.usedUserIds.contains(candidate)).unwrap_or_else(Uuid::new_v4);
        self.usedUserIds.insert(userId);
        userId
    }

    pub fn registerOwner(&mut self, legacyOwner: &str, userId: Uuid) {
        self.ownerUsers.insert(legacyOwner.to_owned(), userId);
    }

    pub fn findUser(&self, legacyOwner: &str) -> Option<Uuid> {
        self.ownerUsers.get(legacyOwner).copied()
    }

    pub fn listUsers(&self) -> Vec<Uuid> {
        self.ownerUsers.values().copied().collect()
    }

    pub fn registerMember(&mut self, legacyUserId: Uuid, userId: Uuid) {
        self.memberUsers.insert(legacyUserId, userId);
    }

    pub fn findMember(&self, legacyUserId: Uuid) -> Option<Uuid> {
        self.memberUsers.get(&legacyUserId).copied()
    }

    pub fn registerFirstDiary(&mut self, ownerId: Uuid, diaryId: Uuid) {
        self.firstDiaries.insert(ownerId, diaryId);
    }

    pub fn registerBook(&mut self, diaryId: Uuid, ownerId: Uuid) {
        self.bookOwners.insert(diaryId, ownerId);
    }

    /// The diary of `ownerId` a book reference names, if it was imported.
    pub fn findDiary(&self, ownerId: Uuid, bookReference: BookReference) -> Option<Uuid> {
        match bookReference {
            BookReference::FirstDiary => self.firstDiaries.get(&ownerId).copied(),
            BookReference::OtherDiary(diaryId) => (self.bookOwners.get(&diaryId) == Some(&ownerId)).then_some(diaryId),
        }
    }

    pub fn registerSharedDiary(&mut self, ownerId: Uuid, diaryId: Uuid) {
        self.sharedDiaries.insert(ownerId, diaryId);
    }

    /// The diary a legacy visit lands on: the owner's published one, or
    /// their first diary (legacy visits did not name a diary).
    pub fn findVisitedDiary(&self, ownerId: Uuid) -> Option<Uuid> {
        self.sharedDiaries.get(&ownerId).or_else(|| self.firstDiaries.get(&ownerId)).copied()
    }

    pub fn registerSticker(&mut self, stickerId: &str) {
        self.stickerIds.insert(stickerId.to_owned());
    }

    pub fn hasSticker(&self, stickerId: &str) -> bool {
        self.stickerIds.contains(stickerId)
    }

    pub fn registerFriendship(&mut self, friendshipId: Uuid) {
        self.friendshipIds.insert(friendshipId);
    }

    pub fn hasFriendship(&self, friendshipId: Uuid) -> bool {
        self.friendshipIds.contains(&friendshipId)
    }
}
