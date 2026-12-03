//! Visitor and member tokens, compatible with the Python API so nobody has
//! to sign in again after the switch.
//!
//! * Visitor: `guest.<issued seconds, 10 digits>.<32 hex>.<HMAC-SHA256 hex>`
//!   signed with `data/access.key` over `guest:<issued>:<id>`, valid 30 days.
//! * Member: `member.<43 url-safe chars>`; only its SHA-256 is stored.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};

use crate::constant::{AccountLimit, Limit, SECONDS_PER_DAY, TokenPart};

type HmacSha256 = Hmac<Sha256>;

const VISITOR_ISSUED_DIGITS: usize = 10;
const VISITOR_IDENTIFIER_HEX: usize = 32;
const VISITOR_SIGNATURE_HEX: usize = 64;

/// The visitor's owner string (`guest-<id>`) when the token is genuine and
/// not expired at `nowSeconds`.
pub fn verifyVisitorToken(accessKey: &str, visitorToken: &str, nowSeconds: i64) -> Option<String> {
    let parts: Vec<&str> = visitorToken.split('.').collect();
    if parts.len() != 4 || parts[0] != TokenPart::VisitorPrefix.getText() {
        return None;
    }
    let (issuedText, visitorIdentifier, signature) = (parts[1], parts[2], parts[3]);
    let wellFormed = isDigits(issuedText, VISITOR_ISSUED_DIGITS)
        && isLowerHex(visitorIdentifier, VISITOR_IDENTIFIER_HEX)
        && isLowerHex(signature, VISITOR_SIGNATURE_HEX);
    if !wellFormed || !isVisitorTokenFresh(issuedText.parse().ok()?, nowSeconds) {
        return None;
    }
    let expectedSignature = signVisitor(accessKey, issuedText, visitorIdentifier);
    let genuine = constantTimeEquals(signature.as_bytes(), expectedSignature.as_bytes());
    genuine.then(|| format!("{}{visitorIdentifier}", TokenPart::VisitorOwnerPrefix.getText()))
}

/// A new visitor token for `visitorIdentifier` (32 lowercase hex).
pub fn issueVisitorToken(accessKey: &str, visitorIdentifier: &str, nowSeconds: i64) -> String {
    let issuedText = format!("{nowSeconds:0width$}", width = VISITOR_ISSUED_DIGITS);
    let signature = signVisitor(accessKey, &issuedText, visitorIdentifier);
    format!("{}.{issuedText}.{visitorIdentifier}.{signature}", TokenPart::VisitorPrefix.getText())
}

/// SHA-256 of a member token, the value stored in `sessions.token_hash`.
pub fn hashSecret(secretText: &str) -> Vec<u8> {
    Sha256::digest(secretText.as_bytes()).to_vec()
}

/// 32 random bytes as 43 url-safe characters (Python `token_urlsafe(32)`).
pub fn createUrlSafeSecret() -> String {
    let mut secretBytes = vec![0u8; AccountLimit::SecretBytes.getCount()];
    getrandom::fill(&mut secretBytes).expect("the operating system provides random bytes");
    URL_SAFE_NO_PAD.encode(secretBytes)
}

/// A new member session token, `member.<43 url-safe characters>`.
pub fn issueMemberToken() -> String {
    format!("{}{}", TokenPart::MemberPrefix.getText(), createUrlSafeSecret())
}

/// The rate-limit key of a client address: HMAC-SHA256 with the access key,
/// so addresses are never stored.
pub fn signClientAddress(accessKey: &str, clientAddress: &str) -> Vec<u8> {
    let mut mac = HmacSha256::new_from_slice(accessKey.as_bytes()).expect("HMAC accepts any key length");
    mac.update(clientAddress.as_bytes());
    mac.finalize().into_bytes().to_vec()
}

/// A signup ticket or OAuth secret: 43 url-safe characters.
pub fn isUrlSafeSecret(secret: &str) -> bool {
    isMemberSecret(secret)
}

pub fn isMemberToken(bearerToken: &str) -> bool {
    bearerToken.strip_prefix(TokenPart::MemberPrefix.getText()).is_some_and(isMemberSecret)
}

fn isMemberSecret(secret: &str) -> bool {
    secret.len() == Limit::MemberSecretCharacters.getCount()
        && secret.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

fn isVisitorTokenFresh(issuedSeconds: i64, nowSeconds: i64) -> bool {
    let tokenAge = nowSeconds - issuedSeconds;
    let maximumAge = Limit::VisitorTokenDays.getValue() * SECONDS_PER_DAY;
    tokenAge >= -Limit::VisitorTokenSkewSeconds.getValue() && tokenAge < maximumAge
}

fn signVisitor(accessKey: &str, issuedText: &str, visitorIdentifier: &str) -> String {
    let message = format!("{}{issuedText}:{visitorIdentifier}", TokenPart::VisitorSignaturePrefix.getText());
    let mut mac = HmacSha256::new_from_slice(accessKey.as_bytes()).expect("HMAC accepts any key length");
    mac.update(message.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

fn constantTimeEquals(left: &[u8], right: &[u8]) -> bool {
    left.len() == right.len() && left.iter().zip(right).fold(0u8, |difference, (a, b)| difference | (a ^ b)) == 0
}

fn isDigits(text: &str, expectedLength: usize) -> bool {
    text.len() == expectedLength && text.bytes().all(|byte| byte.is_ascii_digit())
}

fn isLowerHex(text: &str, expectedLength: usize) -> bool {
    text.len() == expectedLength && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ACCESS_KEY: &str = "unit-test-access-key";
    const VISITOR_IDENTIFIER: &str = "0123456789abcdef0123456789abcdef";
    const NOW_SECONDS: i64 = 1_800_000_000;

    #[test]
    fn issuedVisitorTokenVerifies() {
        let visitorToken = issueVisitorToken(ACCESS_KEY, VISITOR_IDENTIFIER, NOW_SECONDS);
        let owner = verifyVisitorToken(ACCESS_KEY, &visitorToken, NOW_SECONDS + 10);
        assert_eq!(owner.as_deref(), Some("guest-0123456789abcdef0123456789abcdef"));
    }

    #[test]
    fn visitorTokenMatchesPythonSignature() {
        // Python: hmac.new(b'unit-test-access-key',
        //     b'guest:1800000000:0123456789abcdef0123456789abcdef', sha256).hexdigest()
        let visitorToken = issueVisitorToken(ACCESS_KEY, VISITOR_IDENTIFIER, NOW_SECONDS);
        let signature = visitorToken.rsplit('.').next().unwrap();
        assert_eq!(signature, "ba3199fafa8ef42be47254c51ba7c9222df87b874166a74760db02b31799f624");
    }

    #[test]
    fn expiredOrForgedVisitorTokenFails() {
        let visitorToken = issueVisitorToken(ACCESS_KEY, VISITOR_IDENTIFIER, NOW_SECONDS);
        let thirtyDays = 30 * SECONDS_PER_DAY;
        assert!(verifyVisitorToken(ACCESS_KEY, &visitorToken, NOW_SECONDS + thirtyDays).is_none());
        assert!(verifyVisitorToken("another-key", &visitorToken, NOW_SECONDS).is_none());
        assert!(verifyVisitorToken(ACCESS_KEY, &visitorToken, NOW_SECONDS - 120).is_none());
    }

    #[test]
    fn issuedSecretsAreUrlSafeAndUnique() {
        let memberToken = issueMemberToken();
        assert!(isMemberToken(&memberToken));
        assert_ne!(createUrlSafeSecret(), createUrlSafeSecret());
        assert_eq!(signClientAddress("k", "127.0.0.1"), signClientAddress("k", "127.0.0.1"));
        assert_ne!(signClientAddress("k", "127.0.0.1"), signClientAddress("k", "127.0.0.2"));
    }

    #[test]
    fn memberTokenShapeIsChecked() {
        assert!(isMemberToken(&format!("member.{}", "a".repeat(43))));
        assert!(!isMemberToken(&format!("member.{}", "a".repeat(42))));
        assert!(!isMemberToken("guest.abc"));
    }
}
