//! One member's requests run one at a time, like the Python API's owner
//! lock: a table of per-member async mutexes, each removed again once no
//! request holds or waits for it.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use tokio::sync::OwnedMutexGuard;
use uuid::Uuid;

type MemberMutex = Arc<tokio::sync::Mutex<()>>;

#[derive(Clone, Default)]
pub struct MemberLocks {
    lockTable: Arc<Mutex<HashMap<Uuid, MemberMutex>>>,
}

/// Held while the member's request runs; released (and tidied) on drop.
pub struct MemberLockGuard {
    memberLocks: MemberLocks,
    userId: Uuid,
    heldLock: Option<OwnedMutexGuard<()>>,
}

impl MemberLocks {
    /// Waits until no other request of this member is running.
    pub async fn acquireLock(&self, userId: Uuid) -> MemberLockGuard {
        let memberMutex = self.findOrInsertMutex(userId);
        let heldLock = memberMutex.lock_owned().await;
        MemberLockGuard { memberLocks: self.clone(), userId, heldLock: Some(heldLock) }
    }

    /// Members with a request running or waiting.
    pub fn countTrackedMembers(&self) -> usize {
        self.lockTable.lock().unwrap_or_else(PoisonError::into_inner).len()
    }

    fn findOrInsertMutex(&self, userId: Uuid) -> MemberMutex {
        let mut lockTable = self.lockTable.lock().unwrap_or_else(PoisonError::into_inner);
        lockTable.entry(userId).or_default().clone()
    }

    /// Drops the member's mutex when only the table still refers to it.
    fn forgetIdleMutex(&self, userId: Uuid) {
        let mut lockTable = self.lockTable.lock().unwrap_or_else(PoisonError::into_inner);
        if lockTable.get(&userId).is_some_and(|memberMutex| Arc::strong_count(memberMutex) == 1) {
            lockTable.remove(&userId);
        }
    }
}

impl Drop for MemberLockGuard {
    fn drop(&mut self) {
        self.heldLock.take();
        self.memberLocks.forgetIdleMutex(self.userId);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[tokio::test]
    async fn oneMembersRequestsWaitForEachOther() {
        let memberLocks = MemberLocks::default();
        let (member, other) = (Uuid::new_v4(), Uuid::new_v4());
        let first = memberLocks.acquireLock(member).await;
        let otherMember = tokio::time::timeout(Duration::from_millis(50), memberLocks.acquireLock(other)).await;
        assert!(otherMember.is_ok(), "another member is not blocked");
        let second = tokio::time::timeout(Duration::from_millis(50), memberLocks.acquireLock(member)).await;
        assert!(second.is_err(), "the same member waits");
        drop(otherMember);
        drop(first);
        let third = tokio::time::timeout(Duration::from_millis(50), memberLocks.acquireLock(member)).await;
        assert!(third.is_ok());
        drop(third);
        assert_eq!(memberLocks.countTrackedMembers(), 0, "idle mutexes are removed");
    }
}
