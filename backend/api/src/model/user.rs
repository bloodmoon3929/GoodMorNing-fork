use uuid::Uuid;

use crate::constant::CallerKind;

/// The collector making a request: a visitor (signed token) or a member.
#[derive(Clone, Debug)]
pub struct User {
    userId: Uuid,
    callerKind: CallerKind,
    profileReady: bool,
}

impl User {
    pub fn new(userId: Uuid, callerKind: CallerKind, profileReady: bool) -> Self {
        Self { userId, callerKind, profileReady }
    }

    pub fn getUserId(&self) -> Uuid {
        self.userId
    }

    pub fn getCallerKind(&self) -> CallerKind {
        self.callerKind
    }

    pub fn isProfileReady(&self) -> bool {
        self.profileReady
    }

    pub fn isMember(&self) -> bool {
        self.callerKind == CallerKind::Member
    }
}
