//! `/api/collectors/friends*` and `/api/collectors/messages/{thread}`.

use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;

use crate::constant::{ErrorMessage, SocialLimit};
use crate::controller::caller::CollectorMember;
use crate::controller::request_body::parseJsonBody;
use crate::error::{ApiError, ApiResult};
use crate::model::OutgoingMessage;
use crate::service::FriendService;
use crate::state::AppState;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FriendAnswerRequest {
    accept: bool,
}

#[derive(Deserialize)]
pub struct MessagePageQuery {
    before: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MessageRequest {
    id: Uuid,
    text: String,
    #[serde(default, rename = "goods_slot")]
    goodsSlot: Option<i64>,
    #[serde(default)]
    publication: Option<Uuid>,
}

impl MessageRequest {
    /// Trimmed text of 1..=1000 characters and a goods slot in 0..160.
    fn checkMessage(self) -> ApiResult<OutgoingMessage> {
        let text = self.text.trim();
        let textLength = text.chars().count();
        let validText = textLength >= 1 && textLength <= SocialLimit::MessageCharacters.getCount();
        let validSlot = self.goodsSlot.is_none_or(|slot| (0..SocialLimit::GoodsSlots.getValue()).contains(&slot));
        if !validText || !validSlot {
            return Err(ApiError::rejectInput(ErrorMessage::FormInvalid));
        }
        Ok(OutgoingMessage::new(self.id, text.to_owned(), self.goodsSlot, self.publication))
    }
}

/// The path id is the other collector's public id.
pub async fn requestFriend(State(appState): State<AppState>, caller: CollectorMember, Path(publicId): Path<String>) -> ApiResult<Json<Value>> {
    Ok(Json(FriendService::new(&appState, caller.getMember()).requestFriend(&publicId).await?))
}

pub async fn listFriends(State(appState): State<AppState>, caller: CollectorMember) -> ApiResult<Json<Value>> {
    Ok(Json(FriendService::new(&appState, caller.getMember()).listFriends().await?))
}

/// The path id is the friendship (thread) id.
pub async fn respondToFriend(State(appState): State<AppState>, caller: CollectorMember, Path(thread): Path<String>, rawBody: Bytes) -> ApiResult<Json<Value>> {
    let request: FriendAnswerRequest = parseJsonBody(&rawBody, ErrorMessage::FormInvalid)?;
    Ok(Json(FriendService::new(&appState, caller.getMember()).respondToFriend(&thread, request.accept).await?))
}

pub async fn listMessages(State(appState): State<AppState>, caller: CollectorMember, Path(thread): Path<String>, Query(query): Query<MessagePageQuery>) -> ApiResult<Json<Value>> {
    let messages = FriendService::new(&appState, caller.getMember()).listMessages(&thread, query.before.as_deref()).await?;
    Ok(Json(messages))
}

pub async fn sendMessage(State(appState): State<AppState>, caller: CollectorMember, Path(thread): Path<String>, rawBody: Bytes) -> ApiResult<Json<Value>> {
    let request: MessageRequest = parseJsonBody(&rawBody, ErrorMessage::FormInvalid)?;
    let message = request.checkMessage()?;
    Ok(Json(FriendService::new(&appState, caller.getMember()).sendMessage(&thread, &message).await?))
}
