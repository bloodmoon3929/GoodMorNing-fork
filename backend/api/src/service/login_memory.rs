//! What social login keeps only in memory (as the Python API did):
//! signup tickets of identities without an account (10 minutes, at most
//! 2048), and provider access tokens kept up to 10 minutes after a login so
//! withdrawal can also unlink the provider. Only hashes are used as keys.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::constant::{AccountLimit, ErrorMessage, SocialProvider};
use crate::model::SignupTicket;
use crate::service::token_service::{createUrlSafeSecret, hashSecret};

/// Pending signups, keyed by the SHA-256 of the ticket the browser holds.
#[derive(Clone, Default)]
pub struct SignupTickets {
    pendingTickets: Arc<Mutex<HashMap<Vec<u8>, SignupTicket>>>,
}

impl SignupTickets {
    /// Keeps the ticket and returns its secret, or 503 when too many wait.
    pub fn storeTicket(&self, signupTicket: SignupTicket) -> Result<String, ErrorMessage> {
        let mut pendingTickets = self.lockTickets();
        pendingTickets.retain(|_, ticket| !ticket.isExpired(Instant::now()));
        if pendingTickets.len() >= AccountLimit::SignupTickets.getCount() {
            return Err(ErrorMessage::SignupBusy);
        }
        let ticketSecret = createUrlSafeSecret();
        pendingTickets.insert(hashSecret(&ticketSecret), signupTicket);
        Ok(ticketSecret)
    }

    /// The live ticket for `ticketSecret` started from `origin`.
    pub fn findTicket(&self, ticketSecret: &str, origin: &str) -> Option<SignupTicket> {
        let pendingTickets = self.lockTickets();
        let signupTicket = pendingTickets.get(&hashSecret(ticketSecret))?;
        let usable = !signupTicket.isExpired(Instant::now()) && signupTicket.getOrigin() == origin;
        usable.then(|| signupTicket.clone())
    }

    /// Ends the ticket (registered or cancelled from the same origin).
    pub fn removeTicket(&self, ticketSecret: &str, origin: &str) {
        let mut pendingTickets = self.lockTickets();
        let ticketHash = hashSecret(ticketSecret);
        if pendingTickets.get(&ticketHash).is_some_and(|ticket| ticket.getOrigin() == origin) {
            pendingTickets.remove(&ticketHash);
        }
    }

    pub fn forgetExpired(&self) {
        self.lockTickets().retain(|_, ticket| !ticket.isExpired(Instant::now()));
    }

    fn lockTickets(&self) -> MutexGuard<'_, HashMap<Vec<u8>, SignupTicket>> {
        self.pendingTickets.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// A provider access token remembered for one member session.
#[derive(Clone)]
struct HeldProviderToken {
    expiresAt: Instant,
    provider: SocialProvider,
    accessToken: String,
}

/// Provider tokens by session hash; never written to disk or the database.
#[derive(Clone, Default)]
pub struct ProviderTokens {
    heldTokens: Arc<Mutex<HashMap<Vec<u8>, HeldProviderToken>>>,
}

impl ProviderTokens {
    /// Keeps the token for at most 10 minutes (or until `latestExpiry`).
    pub fn rememberToken(&self, sessionHash: Vec<u8>, provider: SocialProvider, accessToken: String, latestExpiry: Option<Instant>) {
        let mut heldTokens = self.lockTokens();
        heldTokens.retain(|_, held| held.expiresAt > Instant::now());
        if heldTokens.len() >= AccountLimit::ProviderTokens.getCount() {
            return;
        }
        let tenMinutes = Instant::now() + Duration::from_secs(AccountLimit::SignupSeconds.getValue() as u64);
        let expiresAt = latestExpiry.map_or(tenMinutes, |latest| latest.min(tenMinutes));
        heldTokens.insert(sessionHash, HeldProviderToken { expiresAt, provider, accessToken });
    }

    pub fn discardToken(&self, sessionHash: &[u8]) {
        self.lockTokens().remove(sessionHash);
    }

    /// Removes and returns the session's token while it is still fresh.
    pub fn takeToken(&self, sessionHash: &[u8]) -> Option<(SocialProvider, String)> {
        let heldToken = self.lockTokens().remove(sessionHash)?;
        (heldToken.expiresAt > Instant::now()).then_some((heldToken.provider, heldToken.accessToken))
    }

    pub fn forgetExpired(&self) {
        self.lockTokens().retain(|_, held| held.expiresAt > Instant::now());
    }

    fn lockTokens(&self) -> MutexGuard<'_, HashMap<Vec<u8>, HeldProviderToken>> {
        self.heldTokens.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn makeTicket(origin: &str, lifetime: Duration) -> SignupTicket {
        SignupTicket::new(SocialProvider::Kakao, "42".into(), "token".into(), origin.into(), vec![1], Instant::now() + lifetime)
    }

    #[test]
    fn ticketsAreBoundToTheirOriginAndExpire() {
        let signupTickets = SignupTickets::default();
        let ticketSecret = signupTickets.storeTicket(makeTicket("https://app.example", Duration::from_secs(60))).unwrap();
        assert_eq!(ticketSecret.len(), 43);
        assert!(signupTickets.findTicket(&ticketSecret, "https://other.example").is_none());
        assert_eq!(signupTickets.findTicket(&ticketSecret, "https://app.example").unwrap().getSubject(), "42");
        signupTickets.removeTicket(&ticketSecret, "https://other.example");
        assert!(signupTickets.findTicket(&ticketSecret, "https://app.example").is_some());
        signupTickets.removeTicket(&ticketSecret, "https://app.example");
        assert!(signupTickets.findTicket(&ticketSecret, "https://app.example").is_none());
        let expiredSecret = signupTickets.storeTicket(makeTicket("https://app.example", Duration::ZERO)).unwrap();
        assert!(signupTickets.findTicket(&expiredSecret, "https://app.example").is_none());
    }

    #[test]
    fn providerTokensAreTakenOnce() {
        let providerTokens = ProviderTokens::default();
        providerTokens.rememberToken(vec![7], SocialProvider::Google, "at".into(), None);
        assert_eq!(providerTokens.takeToken(&[7]).map(|(_, token)| token).as_deref(), Some("at"));
        assert!(providerTokens.takeToken(&[7]).is_none());
        providerTokens.rememberToken(vec![8], SocialProvider::Google, "old".into(), Some(Instant::now()));
        assert!(providerTokens.takeToken(&[8]).is_none());
    }
}
