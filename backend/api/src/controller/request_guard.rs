//! Rules every request passes through, as the Python API's middleware:
//! the Origin (CSRF) check on state-changing methods, one request at a time
//! per member (except the radar's long-poll), and security headers on
//! every response (`no-store` on radar, admin and collectors routes).

use axum::extract::{Request, State};
use axum::http::header::{
    AUTHORIZATION, CACHE_CONTROL, HOST, ORIGIN, PRAGMA, REFERRER_POLICY, X_CONTENT_TYPE_OPTIONS, X_FRAME_OPTIONS,
};
use axum::http::{HeaderMap, HeaderValue, Method};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::config::AppConfig;
use crate::constant::{
    ErrorMessage, PRAGMA_PATH_PREFIXES, SCHEME_SEPARATOR, SecurityHeaderValue, UNCACHED_PATH_PREFIXES,
    UNSERIALIZED_PATH, WEB_SCHEMES,
};
use crate::error::ApiError;
use crate::service::AuthService;
use crate::service::member_lock::MemberLockGuard;
use crate::state::AppState;

pub async fn guardRequest(State(appState): State<AppState>, request: Request, next: Next) -> Response {
    let requestPath = request.uri().path().to_owned();
    if isForeignOrigin(request.method(), request.headers(), appState.getAppConfig()) {
        let refusal = ApiError::forbid(ErrorMessage::ForeignOrigin).into_response();
        return decorateResponse(&requestPath, refusal);
    }
    let memberLock = lockMemberRequests(&appState, &requestPath, request.headers()).await;
    let response = next.run(request).await;
    drop(memberLock);
    decorateResponse(&requestPath, response)
}

/// A non-GET/HEAD/OPTIONS request whose `Origin` is neither allowed nor
/// this server itself (same host, http or https).
fn isForeignOrigin(method: &Method, headers: &HeaderMap, appConfig: &AppConfig) -> bool {
    if matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS) {
        return false;
    }
    let originHeader = match headers.get(ORIGIN) {
        Some(originHeader) if !originHeader.is_empty() => originHeader,
        _ => return false,
    };
    let origin = originHeader.to_str().unwrap_or_default();
    let host = headers.get(HOST).and_then(|value| value.to_str().ok());
    !appConfig.isAllowedOrigin(origin) && !isSameHostOrigin(origin, host)
}

fn isSameHostOrigin(origin: &str, host: Option<&str>) -> bool {
    let (scheme, authority) = match origin.split_once(SCHEME_SEPARATOR) {
        Some(parts) => parts,
        None => return false,
    };
    WEB_SCHEMES.contains(&scheme.to_ascii_lowercase().as_str()) && !authority.is_empty() && host == Some(authority)
}

/// Waits for the member's earlier requests; visitors and the radar's
/// `watch` long-poll are not serialised.
async fn lockMemberRequests(appState: &AppState, requestPath: &str, headers: &HeaderMap) -> Option<MemberLockGuard> {
    if requestPath == UNSERIALIZED_PATH {
        return None;
    }
    let authorizationHeader = headers.get(AUTHORIZATION).and_then(|value| value.to_str().ok());
    let memberId = AuthService::new(appState).findSessionOwner(authorizationHeader).await.ok().flatten()?;
    Some(appState.getMemberLocks().acquireLock(memberId).await)
}

fn decorateResponse(requestPath: &str, mut response: Response) -> Response {
    let headers = response.headers_mut();
    headers.insert(REFERRER_POLICY, makeHeaderValue(SecurityHeaderValue::NoReferrer));
    headers.insert(X_CONTENT_TYPE_OPTIONS, makeHeaderValue(SecurityHeaderValue::NoSniff));
    headers.insert(X_FRAME_OPTIONS, makeHeaderValue(SecurityHeaderValue::SameOrigin));
    if UNCACHED_PATH_PREFIXES.iter().any(|prefix| requestPath.starts_with(prefix)) {
        headers.insert(CACHE_CONTROL, makeHeaderValue(SecurityHeaderValue::NoStore));
    }
    if PRAGMA_PATH_PREFIXES.iter().any(|prefix| requestPath.starts_with(prefix)) {
        headers.insert(PRAGMA, makeHeaderValue(SecurityHeaderValue::NoCache));
    }
    response
}

fn makeHeaderValue(headerValue: SecurityHeaderValue) -> HeaderValue {
    HeaderValue::from_static(headerValue.getText())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sameHostOriginsAreRecognised() {
        assert!(isSameHostOrigin("https://example.org:8790", Some("example.org:8790")));
        assert!(isSameHostOrigin("HTTP://localhost", Some("localhost")));
        assert!(!isSameHostOrigin("https://evil.example", Some("example.org")));
        assert!(!isSameHostOrigin("ftp://example.org", Some("example.org")));
        assert!(!isSameHostOrigin("null", Some("example.org")));
        assert!(!isSameHostOrigin("https://example.org", None));
    }

    #[test]
    fn onlyStateChangingForeignRequestsAreRefused() {
        let appConfig = AppConfig::new(String::new(), Default::default(), String::new());
        let mut headers = HeaderMap::new();
        headers.insert(ORIGIN, HeaderValue::from_static("https://evil.example"));
        assert!(isForeignOrigin(&Method::POST, &headers, &appConfig));
        assert!(!isForeignOrigin(&Method::GET, &headers, &appConfig));
        headers.insert(ORIGIN, HeaderValue::from_static("https://niraaah.github.io"));
        assert!(!isForeignOrigin(&Method::PUT, &headers, &appConfig));
        assert!(!isForeignOrigin(&Method::POST, &HeaderMap::new(), &appConfig));
    }
}
