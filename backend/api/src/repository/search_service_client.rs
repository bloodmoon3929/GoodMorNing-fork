//! The Python search service on this PC (`127.0.0.1:8788`): barcode
//! lookups (UPCitemdb through the isolated gateway) and photo searches.
//! Each call carries `Authorization: Bearer <data/search-service.key>`.

use std::path::Path;
use std::time::Duration;

use serde_json::{Map, Value, json};

use crate::constant::{AccountText, ExternalLookup, GoodsKey, GoodsLimit, GoodsText, TokenPart};
use crate::repository::document_store::readOptionalText;

/// How a photo search ended.
#[derive(Debug)]
pub enum SearchOutcome {
    Completed(Map<String, Value>),
    Failed(String),
}

pub struct SearchServiceClient<'state> {
    httpClient: &'state reqwest::Client,
    serviceUrl: &'state str,
    dataDirectory: &'state Path,
}

impl<'state> SearchServiceClient<'state> {
    pub fn new(httpClient: &'state reqwest::Client, serviceUrl: &'state str, dataDirectory: &'state Path) -> Self {
        Self { httpClient, serviceUrl, dataDirectory }
    }

    /// The service's barcode answer (`{state, item, cached}`), or
    /// `{state: "unavailable"}` when it cannot be reached (10 s).
    pub async fn lookupBarcode(&self, digits: &str) -> Map<String, Value> {
        let unavailable = || json!({ GoodsKey::State.getText(): ExternalLookup::Unavailable.getText() }).as_object().cloned().unwrap_or_default();
        let serviceKey = match self.readServiceKey().await {
            Some(serviceKey) => serviceKey,
            None => return unavailable(),
        };
        let mut lookupUrl = format!("{}{}?", self.serviceUrl, GoodsText::BarcodePath.getText());
        lookupUrl.push_str(&url::form_urlencoded::Serializer::new(String::new()).append_pair(GoodsKey::Code.getText(), digits).finish());
        let timeout = Duration::from_secs(GoodsLimit::LookupTimeoutSeconds.getValue() as u64);
        let sent = self.httpClient.get(lookupUrl).header(reqwest::header::AUTHORIZATION, describeBearer(&serviceKey)).timeout(timeout).send().await;
        let response = match sent {
            Ok(response) if response.status().is_success() => response,
            _ => return unavailable(),
        };
        response.json::<Map<String, Value>>().await.unwrap_or_else(|_| unavailable())
    }

    /// Sends the cropped JPEG (base64) and the query; waits up to 300 s.
    pub async fn searchPhoto(&self, photoBase64: String, searchQuery: String) -> SearchOutcome {
        let unreachable = || SearchOutcome::Failed(GoodsText::SearchUnreachable.getText().to_owned());
        let serviceKey = match self.readServiceKey().await {
            Some(serviceKey) => serviceKey,
            None => return unreachable(),
        };
        let requestBody = json!({ GoodsKey::Photo.getText(): photoBase64, GoodsKey::Query.getText(): searchQuery });
        let timeout = Duration::from_secs(GoodsLimit::SearchTimeoutSeconds.getValue() as u64);
        let sent = self.httpClient.post(format!("{}{}", self.serviceUrl, GoodsText::SearchPath.getText()))
            .header(reqwest::header::AUTHORIZATION, describeBearer(&serviceKey))
            .json(&requestBody).timeout(timeout).send().await;
        match sent {
            Ok(response) => readSearchAnswer(response).await,
            Err(_) => unreachable(),
        }
    }

    async fn readServiceKey(&self) -> Option<String> {
        let keyPath = self.dataDirectory.join(AccountText::SearchServiceKeyFile.getText());
        let keyText = readOptionalText(&keyPath).await.ok().flatten()?;
        Some(keyText.trim().to_owned()).filter(|key| !key.is_empty())
    }
}

/// 200 with an object: completed. Otherwise the service's `detail` (or
/// the default message); an unreadable answer counts as unreachable.
async fn readSearchAnswer(response: reqwest::Response) -> SearchOutcome {
    let succeeded = response.status() == reqwest::StatusCode::OK;
    let answer = match response.json::<Value>().await {
        Ok(answer) => answer,
        Err(_) => return SearchOutcome::Failed(GoodsText::SearchUnreachable.getText().to_owned()),
    };
    if succeeded {
        return answer.as_object().cloned().map_or_else(|| SearchOutcome::Failed(GoodsText::SearchUnreachable.getText().to_owned()), SearchOutcome::Completed);
    }
    let detailText = answer.get(GoodsKey::Detail.getText()).and_then(Value::as_str).unwrap_or(GoodsText::SearchFailed.getText());
    SearchOutcome::Failed(detailText.to_owned())
}

fn describeBearer(serviceKey: &str) -> String {
    format!("{}{serviceKey}", TokenPart::BearerPrefix.getText())
}
