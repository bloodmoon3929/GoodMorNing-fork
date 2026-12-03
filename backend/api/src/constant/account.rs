//! Fixed strings and limits of accounts: social login (Google, Kakao,
//! Naver), signup, profile, logout and withdrawal.

/// A social login provider.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SocialProvider {
    Google,
    Kakao,
    Naver,
}

/// Every provider, in the order `/auth/providers` lists them.
pub const SOCIAL_PROVIDERS: [SocialProvider; 3] = [SocialProvider::Google, SocialProvider::Kakao, SocialProvider::Naver];

impl SocialProvider {
    pub const fn getText(self) -> &'static str {
        match self {
            SocialProvider::Google => "google",
            SocialProvider::Kakao => "kakao",
            SocialProvider::Naver => "naver",
        }
    }

    pub fn parseText(providerText: &str) -> Option<Self> {
        SOCIAL_PROVIDERS.into_iter().find(|provider| provider.getText() == providerText)
    }

    /// Prefix of the setting names (`GOOGLE_CLIENT_ID`, `NAVER_LOGIN_CLIENT_ID`…).
    pub const fn getSettingPrefix(self) -> &'static str {
        match self {
            SocialProvider::Google => "GOOGLE_",
            SocialProvider::Kakao => "KAKAO_",
            SocialProvider::Naver => "NAVER_LOGIN_",
        }
    }

    /// The `scope` the authorize address carries (Google only).
    pub const fn getScope(self) -> Option<&'static str> {
        match self {
            SocialProvider::Google => Some("openid"),
            SocialProvider::Kakao | SocialProvider::Naver => None,
        }
    }

    /// The provider's real address for one step of the login.
    pub const fn getEndpoint(self, providerEndpoint: ProviderEndpoint) -> &'static str {
        match (self, providerEndpoint) {
            (SocialProvider::Google, ProviderEndpoint::Authorize) => "https://accounts.google.com/o/oauth2/v2/auth",
            (SocialProvider::Google, ProviderEndpoint::Token) => "https://oauth2.googleapis.com/token",
            (SocialProvider::Google, ProviderEndpoint::Profile) => "https://openidconnect.googleapis.com/v1/userinfo",
            (SocialProvider::Google, ProviderEndpoint::Revoke) => "https://oauth2.googleapis.com/revoke",
            (SocialProvider::Kakao, ProviderEndpoint::Authorize) => "https://kauth.kakao.com/oauth/authorize",
            (SocialProvider::Kakao, ProviderEndpoint::Token) => "https://kauth.kakao.com/oauth/token",
            (SocialProvider::Kakao, ProviderEndpoint::Profile) => "https://kapi.kakao.com/v2/user/me",
            (SocialProvider::Kakao, ProviderEndpoint::Revoke) => "https://kapi.kakao.com/v1/user/unlink",
            (SocialProvider::Naver, ProviderEndpoint::Authorize) => "https://nid.naver.com/oauth2.0/authorize",
            (SocialProvider::Naver, ProviderEndpoint::Token) => "https://nid.naver.com/oauth2.0/token",
            (SocialProvider::Naver, ProviderEndpoint::Profile) => "https://openapi.naver.com/v1/nid/me",
            (SocialProvider::Naver, ProviderEndpoint::Revoke) => "https://nid.naver.com/oauth2.0/revoke",
        }
    }
}

/// The steps of a login that talk to the provider. `getPathSegment` is the
/// path a configured test provider serves (`<base>/<provider>/<segment>`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderEndpoint {
    Authorize,
    Token,
    Profile,
    Revoke,
}

impl ProviderEndpoint {
    pub const fn getPathSegment(self) -> &'static str {
        match self {
            ProviderEndpoint::Authorize => "authorize",
            ProviderEndpoint::Token => "token",
            ProviderEndpoint::Profile => "profile",
            ProviderEndpoint::Revoke => "revoke",
        }
    }
}

/// Setting names after the provider prefix.
#[derive(Clone, Copy, Debug)]
pub enum ProviderSettingName {
    ClientId,
    ClientSecret,
    CallbackUrl,
}

impl ProviderSettingName {
    pub const fn getText(self) -> &'static str {
        match self {
            ProviderSettingName::ClientId => "CLIENT_ID",
            ProviderSettingName::ClientSecret => "CLIENT_SECRET",
            ProviderSettingName::CallbackUrl => "CALLBACK_URL",
        }
    }
}

/// Keys of the `/auth` JSON requests and responses.
#[derive(Clone, Copy, Debug)]
pub enum AuthField {
    AuthorizeUrl,
    State,
    Verifier,
    SignupToken,
    ExpiresIn,
    GuestPromoted,
    Enabled,
    CallbackUrl,
    Version,
    Operator,
    Contact,
    Terms,
    Privacy,
    Cancelled,
    Done,
    Deleted,
    Pending,
    ProviderUnlinked,
    HasAvatar,
    Provider,
    ProfileCreated,
}

/// Keys in the same order as the variants above.
const AUTH_FIELD_TEXTS: [&str; 21] = [
    "authorize_url", // AuthorizeUrl
    "state", // State
    "verifier", // Verifier
    "signup_token", // SignupToken
    "expires_in", // ExpiresIn
    "guest_promoted", // GuestPromoted
    "enabled", // Enabled
    "callback_url", // CallbackUrl
    "version", // Version
    "operator", // Operator
    "contact", // Contact
    "terms", // Terms
    "privacy", // Privacy
    "cancelled", // Cancelled
    "ok", // Done
    "deleted", // Deleted
    "pending", // Pending
    "provider_unlinked", // ProviderUnlinked
    "has_avatar", // HasAvatar
    "provider", // Provider
    "profile_created", // ProfileCreated
];

impl AuthField {
    pub const fn getText(self) -> &'static str {
        AUTH_FIELD_TEXTS[self as usize]
    }
}

/// Names and values of the OAuth 2.0 protocol and the providers' answers.
#[derive(Clone, Copy, Debug)]
pub enum ProviderField {
    ResponseType,
    ClientId,
    ClientSecret,
    RedirectUri,
    State,
    Scope,
    GrantType,
    Code,
    AccessToken,
    Error,
    GoogleSubject,
    Identifier,
    NaverResultCode,
    NaverResponse,
    Token,
    TokenTypeHint,
    CodeResponseType,
    AuthorizationCodeGrant,
    NaverSuccessCode,
}

/// Texts in the same order as the variants above.
const PROVIDER_FIELD_TEXTS: [&str; 19] = [
    "response_type", // ResponseType
    "client_id", // ClientId
    "client_secret", // ClientSecret
    "redirect_uri", // RedirectUri
    "state", // State
    "scope", // Scope
    "grant_type", // GrantType
    "code", // Code
    "access_token", // AccessToken
    "error", // Error
    "sub", // GoogleSubject
    "id", // Identifier
    "resultcode", // NaverResultCode
    "response", // NaverResponse
    "token", // Token
    "token_type_hint", // TokenTypeHint
    "code", // CodeResponseType
    "authorization_code", // AuthorizationCodeGrant
    "00", // NaverSuccessCode
];

impl ProviderField {
    pub const fn getText(self) -> &'static str {
        PROVIDER_FIELD_TEXTS[self as usize]
    }
}

/// Fixed account texts: legal notice, names, file names and headers.
#[derive(Clone, Copy, Debug)]
pub enum AccountText {
    Operator,
    Contact,
    TermsFile,
    PrivacyFile,
    AuthSettingsFile,
    NewMemberName,
    DeletingName,
    DeletionWord,
    DeletedMessage,
    DeletionPendingMessage,
    CallbackPrefix,
    CallbackSuffix,
    HttpsScheme,
    UnknownClient,
    CloudflareRay,
    CloudflareClientAddress,
    LoginLockPrefix,
    IdentityLockSeparator,
    BackupsFolder,
    FormContentType,
    NicknamePunctuation,
    SearchServiceKeyFile,
}

/// Texts in the same order as the variants above.
const ACCOUNT_TEXTS: [&str; 22] = [
    "Team GoodGeeks", // Operator
    "goodgeeks.info@gmail.com", // Contact
    "TERMS.md", // TermsFile
    "PRIVACY.md", // PrivacyFile
    "auth.local.json", // AuthSettingsFile
    "새 수집가", // NewMemberName
    "탈퇴 처리 중", // DeletingName
    "회원탈퇴", // DeletionWord
    "탈퇴했어요. 관리 백업은 최대 7일 뒤 삭제돼요.", // DeletedMessage
    "접속을 차단하고 삭제를 접수했어요. 남은 파일 삭제는 자동 재시도해요.", // DeletionPendingMessage
    "https://niraaah.github.io/GoodMorNing/auth/", // CallbackPrefix
    ".html", // CallbackSuffix
    "https", // HttpsScheme
    "unknown", // UnknownClient
    "cf-ray", // CloudflareRay
    "cf-connecting-ip", // CloudflareClientAddress
    "oauth-start:", // LoginLockPrefix
    ":", // IdentityLockSeparator
    "backups", // BackupsFolder
    "application/x-www-form-urlencoded", // FormContentType
    " ._-", // NicknamePunctuation
    "search-service.key", // SearchServiceKeyFile
];

impl AccountText {
    pub const fn getText(self) -> &'static str {
        ACCOUNT_TEXTS[self as usize]
    }
}

/// Numeric limits of accounts.
#[derive(Clone, Copy, Debug)]
pub enum AccountLimit {
    AttemptMinutes,
    AttemptsPerClient,
    SignupSeconds,
    SignupTickets,
    ProviderTokens,
    SessionDays,
    RetiredVisitorDays,
    NicknameShortest,
    NicknameLongest,
    NicknameRawLongest,
    PhotoTextLongest,
    AvatarBytes,
    AvatarPixels,
    AvatarSide,
    AvatarQuality,
    ProfileBodyBytes,
    SmallBodyBytes,
    ConfirmationLongest,
    StateShortest,
    StateLongest,
    CodeLongest,
    SubjectLongest,
    SignupTokenCharacters,
    ProviderTimeoutSeconds,
    RevokeTimeoutSeconds,
    MaintenanceSeconds,
    BackupDays,
    RevokedSessionDays,
    SecretBytes,
    LoginBodyBytes,
}

/// Values in the same order as the variants above.
const ACCOUNT_LIMIT_VALUES: [i64; 30] = [
    10, // AttemptMinutes
    30, // AttemptsPerClient
    600, // SignupSeconds
    2048, // SignupTickets
    2048, // ProviderTokens
    7, // SessionDays
    31, // RetiredVisitorDays
    2, // NicknameShortest
    20, // NicknameLongest
    40, // NicknameRawLongest
    2_800_000, // PhotoTextLongest
    2 * 1024 * 1024, // AvatarBytes
    12_000_000, // AvatarPixels
    256, // AvatarSide
    85, // AvatarQuality
    2_900_000, // ProfileBodyBytes
    1024, // SmallBodyBytes
    40, // ConfirmationLongest
    32, // StateShortest
    128, // StateLongest
    2048, // CodeLongest
    200, // SubjectLongest
    43, // SignupTokenCharacters
    15, // ProviderTimeoutSeconds
    8, // RevokeTimeoutSeconds
    60, // MaintenanceSeconds
    7, // BackupDays
    1, // RevokedSessionDays
    32, // SecretBytes
    4096, // LoginBodyBytes
];

impl AccountLimit {
    pub const fn getValue(self) -> i64 {
        ACCOUNT_LIMIT_VALUES[self as usize]
    }

    pub const fn getCount(self) -> usize {
        self.getValue() as usize
    }
}
