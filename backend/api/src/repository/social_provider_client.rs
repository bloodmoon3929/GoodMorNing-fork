//! HTTP calls to the social providers: code exchange, profile, revoke.
//! Secrets travel only in request bodies and headers and are never logged.

use std::time::Duration;

use serde_json::Value;

use crate::constant::{AccountLimit, AccountText, ProviderField, SocialProvider, TokenPart};
use crate::model::ProviderSettings;

pub struct SocialProviderClient<'state> {
    httpClient: &'state reqwest::Client,
}

impl<'state> SocialProviderClient<'state> {
    pub fn new(httpClient: &'state reqwest::Client) -> Self {
        Self { httpClient }
    }

    /// The token endpoint's JSON answer for an authorization code, or
    /// `None` when the call failed or did not answer 2xx.
    pub async fn exchangeCode(&self, tokenEndpoint: &str, providerSettings: &ProviderSettings, authorizationCode: &str, stateSecret: &str) -> Option<Value> {
        let formBody = describeCodeForm(providerSettings, authorizationCode, stateSecret);
        self.postForm(tokenEndpoint, formBody, AccountLimit::ProviderTimeoutSeconds).await
    }

    /// The profile endpoint's JSON answer for an access token.
    pub async fn fetchProfile(&self, profileEndpoint: &str, accessToken: &str) -> Option<Value> {
        let response = self.httpClient.get(profileEndpoint)
            .header(reqwest::header::AUTHORIZATION, format!("{}{accessToken}", TokenPart::BearerPrefix.getText()))
            .timeout(describeTimeout(AccountLimit::ProviderTimeoutSeconds))
            .send().await.ok()?;
        readSuccessfulJson(response).await
    }

    /// Unlinks the app from the member's provider account (Kakao unlink,
    /// Naver/Google revoke). `true` only on a 200 answer.
    pub async fn revokeToken(&self, revokeEndpoint: &str, providerSettings: &ProviderSettings, accessToken: &str) -> bool {
        let request = match providerSettings.getProvider() {
            SocialProvider::Kakao => self.httpClient.post(revokeEndpoint)
                .header(reqwest::header::AUTHORIZATION, format!("{}{accessToken}", TokenPart::BearerPrefix.getText())),
            SocialProvider::Naver | SocialProvider::Google => self.httpClient.post(revokeEndpoint)
                .header(reqwest::header::CONTENT_TYPE, AccountText::FormContentType.getText())
                .body(describeRevokeForm(providerSettings, accessToken)),
        };
        let sent = request.timeout(describeTimeout(AccountLimit::RevokeTimeoutSeconds)).send().await;
        sent.is_ok_and(|response| response.status() == reqwest::StatusCode::OK)
    }

    async fn postForm(&self, endpoint: &str, formBody: String, timeoutLimit: AccountLimit) -> Option<Value> {
        let response = self.httpClient.post(endpoint)
            .header(reqwest::header::CONTENT_TYPE, AccountText::FormContentType.getText())
            .body(formBody)
            .timeout(describeTimeout(timeoutLimit))
            .send().await.ok()?;
        readSuccessfulJson(response).await
    }
}

/// The authorization-code grant (Naver also wants the state back).
fn describeCodeForm(providerSettings: &ProviderSettings, authorizationCode: &str, stateSecret: &str) -> String {
    let mut formBody = url::form_urlencoded::Serializer::new(String::new());
    formBody
        .append_pair(ProviderField::GrantType.getText(), ProviderField::AuthorizationCodeGrant.getText())
        .append_pair(ProviderField::ClientId.getText(), providerSettings.getClientId())
        .append_pair(ProviderField::ClientSecret.getText(), providerSettings.getClientSecret())
        .append_pair(ProviderField::Code.getText(), authorizationCode)
        .append_pair(ProviderField::RedirectUri.getText(), providerSettings.getCallbackUrl());
    if providerSettings.getProvider() == SocialProvider::Naver {
        formBody.append_pair(ProviderField::State.getText(), stateSecret);
    }
    formBody.finish()
}

/// Google: `token`; Naver: client, secret, token and its type.
fn describeRevokeForm(providerSettings: &ProviderSettings, accessToken: &str) -> String {
    let mut formBody = url::form_urlencoded::Serializer::new(String::new());
    if providerSettings.getProvider() == SocialProvider::Naver {
        formBody
            .append_pair(ProviderField::ClientId.getText(), providerSettings.getClientId())
            .append_pair(ProviderField::ClientSecret.getText(), providerSettings.getClientSecret())
            .append_pair(ProviderField::TokenTypeHint.getText(), ProviderField::AccessToken.getText());
    }
    formBody.append_pair(ProviderField::Token.getText(), accessToken);
    formBody.finish()
}

async fn readSuccessfulJson(response: reqwest::Response) -> Option<Value> {
    if !response.status().is_success() {
        return None;
    }
    response.json::<Value>().await.ok()
}

fn describeTimeout(timeoutLimit: AccountLimit) -> Duration {
    Duration::from_secs(timeoutLimit.getValue() as u64)
}
