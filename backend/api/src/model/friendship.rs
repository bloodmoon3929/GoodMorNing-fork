use uuid::Uuid;

use crate::constant::{FriendshipStatus, RelationState};

/// A friendship (or a pending request) between two members; `userA` is
/// always the smaller id.
#[derive(Clone, Debug)]
pub struct Friendship {
    friendshipId: Uuid,
    userA: Uuid,
    userB: Uuid,
    requestedBy: Uuid,
    status: String,
}

impl Friendship {
    pub fn new(friendshipId: Uuid, (userA, userB): (Uuid, Uuid), requestedBy: Uuid, status: String) -> Self {
        Self { friendshipId, userA, userB, requestedBy, status }
    }

    pub fn getFriendshipId(&self) -> Uuid {
        self.friendshipId
    }

    pub fn getRequestedBy(&self) -> Uuid {
        self.requestedBy
    }

    pub fn hasStatus(&self, status: FriendshipStatus) -> bool {
        self.status == status.getText()
    }

    /// The member on the other side of the friendship from `userId`.
    pub fn getOtherUser(&self, userId: Uuid) -> Uuid {
        if self.userA == userId {
            return self.userB;
        }
        self.userA
    }

    /// `accepted`/`closed`, or `sent`/`received` for a pending request.
    pub fn describeStateFor(&self, userId: Uuid) -> RelationState {
        if self.hasStatus(FriendshipStatus::Accepted) {
            return RelationState::Accepted;
        }
        if self.hasStatus(FriendshipStatus::Closed) {
            return RelationState::Closed;
        }
        if self.requestedBy == userId {
            return RelationState::Sent;
        }
        RelationState::Received
    }
}
