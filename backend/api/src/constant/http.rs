//! Values of the cross-cutting HTTP rules: response headers, the paths
//! that are never cached, and the Origin (CSRF) check.

/// Header values added to responses.
#[derive(Clone, Copy, Debug)]
pub enum SecurityHeaderValue {
    NoReferrer,
    NoSniff,
    SameOrigin,
    NoStore,
    NoCache,
}

impl SecurityHeaderValue {
    pub const fn getText(self) -> &'static str {
        match self {
            SecurityHeaderValue::NoReferrer => "no-referrer",
            SecurityHeaderValue::NoSniff => "nosniff",
            SecurityHeaderValue::SameOrigin => "SAMEORIGIN",
            SecurityHeaderValue::NoStore => "no-store",
            SecurityHeaderValue::NoCache => "no-cache",
        }
    }
}

/// Path prefixes whose responses get `Cache-Control: no-store` (accounts,
/// goods and the catalog as in the Python API too).
pub const UNCACHED_PATH_PREFIXES: [&str; 6] = [
    "/api/nearby/", "/api/admin/", "/api/collectors/", "/auth/", "/api/goods/", "/api/presentation/",
];

/// Path prefixes whose responses also get `Pragma: no-cache` (the Python
/// radar, collectors and social login responses carried it).
pub const PRAGMA_PATH_PREFIXES: [&str; 3] = ["/api/nearby/", "/api/collectors/", "/auth/"];

/// The long-poll that must not wait for the member's other requests.
pub const UNSERIALIZED_PATH: &str = "/api/nearby/watch";

/// Origins may only use these schemes when matched against the host.
pub const WEB_SCHEMES: [&str; 2] = ["http", "https"];
pub const SCHEME_SEPARATOR: &str = "://";
