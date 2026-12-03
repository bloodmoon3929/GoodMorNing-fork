//! Pure social-login rules, as the Python API's `social_auth.py`: reading
//! a provider's settings, the authorize address, the callback origin, and
//! what a provider's token and profile answers must contain.

use serde_json::{Map, Value};
use url::Url;

use crate::constant::{AccountLimit, AccountText, ErrorMessage, ProviderField, ProviderSettingName, SocialProvider};
use crate::model::ProviderSettings;

/// Settings from the file values, each overridable by a variable of the
/// same name. The callback must be a plain `https` address.
pub fn parseProviderSettings(provider: SocialProvider, fileValues: &Map<String, Value>, readOverride: &dyn Fn(&str) -> Option<String>) -> Result<ProviderSettings, ErrorMessage> {
    let readSetting = |settingName: ProviderSettingName| {
        let fullName = format!("{}{}", provider.getSettingPrefix(), settingName.getText());
        readOverride(&fullName).filter(|value| !value.is_empty()).unwrap_or_else(|| describeFileValue(fileValues.get(&fullName)))
    };
    let mut callbackUrl = readSetting(ProviderSettingName::CallbackUrl);
    if callbackUrl.is_empty() {
        callbackUrl = format!("{}{}{}", AccountText::CallbackPrefix.getText(), provider.getText(), AccountText::CallbackSuffix.getText());
    }
    describeCallbackOrigin(&callbackUrl).ok_or(ErrorMessage::LoginSettingsInvalid)?;
    let clientId = readSetting(ProviderSettingName::ClientId);
    Ok(ProviderSettings::new(provider, clientId, readSetting(ProviderSettingName::ClientSecret), callbackUrl))
}

/// `str(value)` of a JSON setting, empty when missing or null.
fn describeFileValue(fileValue: Option<&Value>) -> String {
    match fileValue {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(text)) => text.clone(),
        Some(otherValue) => otherValue.to_string(),
    }
}

/// `https://host[:port]` of a valid callback: https, a host, and no user,
/// password, query or fragment.
pub fn describeCallbackOrigin(callbackUrl: &str) -> Option<String> {
    let parsedUrl = Url::parse(callbackUrl).ok()?;
    let plainAddress = parsedUrl.scheme() == AccountText::HttpsScheme.getText()
        && parsedUrl.host_str().is_some_and(|host| !host.is_empty())
        && parsedUrl.username().is_empty()
        && parsedUrl.password().is_none()
        && parsedUrl.query().is_none()
        && parsedUrl.fragment().is_none();
    plainAddress.then(|| parsedUrl.origin().ascii_serialization())
}

/// The provider's authorize address: response type, client, callback,
/// state, and Google's `openid` scope. No PKCE (as the Python API).
pub fn buildAuthorizeUrl(authorizeEndpoint: &str, providerSettings: &ProviderSettings, stateSecret: &str) -> String {
    let mut queryText = url::form_urlencoded::Serializer::new(String::new());
    queryText
        .append_pair(ProviderField::ResponseType.getText(), ProviderField::CodeResponseType.getText())
        .append_pair(ProviderField::ClientId.getText(), providerSettings.getClientId())
        .append_pair(ProviderField::RedirectUri.getText(), providerSettings.getCallbackUrl())
        .append_pair(ProviderField::State.getText(), stateSecret);
    if let Some(scope) = providerSettings.getProvider().getScope() {
        queryText.append_pair(ProviderField::Scope.getText(), scope);
    }
    format!("{authorizeEndpoint}?{}", queryText.finish())
}

/// The access token of a successful token answer.
pub fn readAccessToken(tokenAnswer: &Value) -> Option<String> {
    let answerFields = tokenAnswer.as_object()?;
    if answerFields.get(ProviderField::Error.getText()).is_some_and(isTruthy) {
        return None;
    }
    let accessToken = answerFields.get(ProviderField::AccessToken.getText())?.as_str()?;
    (!accessToken.is_empty()).then(|| accessToken.to_owned())
}

fn isTruthy(fieldValue: &Value) -> bool {
    match fieldValue {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::String(text) => !text.is_empty(),
        Value::Number(number) => number.as_f64() != Some(0.0),
        Value::Array(items) => !items.is_empty(),
        Value::Object(fields) => !fields.is_empty(),
    }
}

/// The account id in a provider's profile answer: Google `sub`, Kakao `id`,
/// Naver `response.id` (with `resultcode` "00").
pub fn readProviderSubject(provider: SocialProvider, profileAnswer: &Value) -> Option<String> {
    let subjectValue = match provider {
        SocialProvider::Google => profileAnswer.get(ProviderField::GoogleSubject.getText())?,
        SocialProvider::Kakao => profileAnswer.get(ProviderField::Identifier.getText())?,
        SocialProvider::Naver => readNaverSubject(profileAnswer)?,
    };
    let subjectText = match subjectValue {
        Value::String(text) => text.clone(),
        Value::Number(number) if number.is_i64() || number.is_u64() => number.to_string(),
        _ => return None,
    };
    let lengthAllowed = (1..=AccountLimit::SubjectLongest.getCount()).contains(&subjectText.chars().count());
    (lengthAllowed && !subjectText.trim().is_empty() && subjectText.trim() == subjectText).then_some(subjectText)
}

fn readNaverSubject(profileAnswer: &Value) -> Option<&Value> {
    let succeeded = profileAnswer.get(ProviderField::NaverResultCode.getText()).and_then(Value::as_str) == Some(ProviderField::NaverSuccessCode.getText());
    let response = profileAnswer.get(ProviderField::NaverResponse.getText()).filter(|response| response.is_object());
    response.filter(|_| succeeded)?.get(ProviderField::Identifier.getText())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn noOverride(_: &str) -> Option<String> {
        None
    }

    #[test]
    fn settingsComeFromTheFileAndVariables() {
        let fileValues = json!({"GOOGLE_CLIENT_ID": "file-id", "GOOGLE_CLIENT_SECRET": "file-secret", "NAVER_LOGIN_CLIENT_ID": 7});
        let fileValues = fileValues.as_object().unwrap();
        let google = parseProviderSettings(SocialProvider::Google, fileValues, &noOverride).unwrap();
        assert_eq!((google.getClientId(), google.getClientSecret()), ("file-id", "file-secret"));
        assert_eq!(google.getCallbackUrl(), "https://niraaah.github.io/GoodMorNing/auth/google.html");
        assert!(google.isConfigured());
        let overridden = parseProviderSettings(SocialProvider::Google, fileValues, &|name: &str| (name == "GOOGLE_CLIENT_ID").then(|| "env-id".to_owned())).unwrap();
        assert_eq!(overridden.getClientId(), "env-id");
        assert_ne!(overridden.getConfigHash(), google.getConfigHash());
        let naver = parseProviderSettings(SocialProvider::Naver, fileValues, &noOverride).unwrap();
        assert_eq!(naver.getClientId(), "7");
        assert!(!naver.isConfigured());
    }

    #[test]
    fn callbacksMustBePlainHttps() {
        for badCallback in ["http://example.org/cb", "https://user@example.org/cb", "https://example.org/cb?x=1", "https://example.org/cb#x", "nope"] {
            let fileValues = json!({"KAKAO_CALLBACK_URL": badCallback});
            let parsed = parseProviderSettings(SocialProvider::Kakao, fileValues.as_object().unwrap(), &noOverride);
            assert!(matches!(parsed, Err(ErrorMessage::LoginSettingsInvalid)), "{badCallback}");
        }
        assert_eq!(describeCallbackOrigin("https://example.org:8443/auth/kakao.html").as_deref(), Some("https://example.org:8443"));
    }

    #[test]
    fn authorizeAddressCarriesTheProtocolFields() {
        let settings = ProviderSettings::new(SocialProvider::Google, "id 1".into(), "secret".into(), "https://app.example/auth/google.html".into());
        let authorizeUrl = buildAuthorizeUrl("https://accounts.example/auth", &settings, "state-1");
        assert_eq!(authorizeUrl, "https://accounts.example/auth?response_type=code&client_id=id+1&redirect_uri=https%3A%2F%2Fapp.example%2Fauth%2Fgoogle.html&state=state-1&scope=openid");
        let kakao = ProviderSettings::new(SocialProvider::Kakao, "id".into(), "secret".into(), "https://app.example/cb".into());
        assert!(!buildAuthorizeUrl("https://kakao.example/authorize", &kakao, "s").contains("scope"));
        assert!(!authorizeUrl.contains("secret"));
    }

    #[test]
    fn tokenAndProfileAnswersAreChecked() {
        assert_eq!(readAccessToken(&json!({"access_token": "abc"})).as_deref(), Some("abc"));
        assert!(readAccessToken(&json!({"access_token": "abc", "error": "invalid_grant"})).is_none());
        assert!(readAccessToken(&json!({"access_token": ""})).is_none());
        assert!(readAccessToken(&json!(["abc"])).is_none());
        assert_eq!(readProviderSubject(SocialProvider::Google, &json!({"sub": "1234"})).as_deref(), Some("1234"));
        assert_eq!(readProviderSubject(SocialProvider::Kakao, &json!({"id": 98765})).as_deref(), Some("98765"));
        assert_eq!(readProviderSubject(SocialProvider::Naver, &json!({"resultcode": "00", "response": {"id": "n-1"}})).as_deref(), Some("n-1"));
        assert!(readProviderSubject(SocialProvider::Naver, &json!({"resultcode": "01", "response": {"id": "n-1"}})).is_none());
        assert!(readProviderSubject(SocialProvider::Kakao, &json!({"id": true})).is_none());
        assert!(readProviderSubject(SocialProvider::Kakao, &json!({"id": 1.5})).is_none());
        assert!(readProviderSubject(SocialProvider::Google, &json!({"sub": " padded"})).is_none());
        assert!(readProviderSubject(SocialProvider::Google, &json!({"sub": "x".repeat(201)})).is_none());
    }
}
