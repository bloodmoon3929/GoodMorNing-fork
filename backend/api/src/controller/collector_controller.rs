//! `/api/collectors/*` (publication, public diaries, guestbook, visits)
//! and `GET /api/nearby/collectors`.

use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::response::Response;
use serde::Deserialize;
use serde_json::Value;

use crate::constant::{ErrorMessage, SocialLimit};
use crate::controller::caller::CollectorMember;
use crate::controller::file_response::respondWithFile;
use crate::controller::request_body::parseJsonBody;
use crate::error::{ApiError, ApiResult};
use crate::service::CollectorService;
use crate::service::diary_access::parseIdentifier;
use crate::state::AppState;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublicationRequest {
    #[serde(default)]
    page: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BrowsePublicationRequest {
    book: Option<String>,
    page: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SharingRequest {
    book: String,
    friends: bool,
    radar: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SharingRefreshRequest {
    book: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuestNoteRequest {
    note: String,
}

#[derive(Deserialize)]
pub struct ImageQuery {
    revision: Option<String>,
}

pub async fn listSharing(State(appState): State<AppState>, caller: CollectorMember) -> ApiResult<Json<Value>> {
    Ok(Json(CollectorService::new(&appState, caller.getMember()).listSharing().await?))
}

pub async fn updateSharing(State(appState): State<AppState>, caller: CollectorMember, rawBody: Bytes) -> ApiResult<Json<Value>> {
    let request: SharingRequest = parseJsonBody(&rawBody, ErrorMessage::InvalidDiaryAddress)?;
    let service = CollectorService::new(&appState, caller.getMember());
    Ok(Json(service.updateSharing(&request.book, (request.friends, request.radar)).await?))
}

pub async fn refreshSharing(State(appState): State<AppState>, caller: CollectorMember, rawBody: Bytes) -> ApiResult<Json<Value>> {
    let request: SharingRefreshRequest = parseJsonBody(&rawBody, ErrorMessage::InvalidDiaryAddress)?;
    Ok(Json(CollectorService::new(&appState, caller.getMember()).refreshSharing(&request.book).await?))
}

pub async fn readPublication(State(appState): State<AppState>, caller: CollectorMember) -> ApiResult<Json<Value>> {
    Ok(Json(CollectorService::new(&appState, caller.getMember()).readPublication().await?))
}

/// `{page}`: a diary page key, or `null` to stop publishing.
pub async fn publishPage(State(appState): State<AppState>, caller: CollectorMember, rawBody: Bytes) -> ApiResult<Json<Value>> {
    let request: PublicationRequest = parseJsonBody(&rawBody, ErrorMessage::InvalidPageAddress)?;
    let published = CollectorService::new(&appState, caller.getMember()).publishPage(request.page.as_deref()).await?;
    Ok(Json(published))
}

pub async fn readCollectorProfile(State(appState): State<AppState>, caller: CollectorMember, Path(publicId): Path<String>) -> ApiResult<Json<Value>> {
    Ok(Json(CollectorService::new(&appState, caller.getMember()).readCollectorProfile(&publicId).await?))
}

pub async fn listBrowse(State(appState): State<AppState>, caller: CollectorMember) -> ApiResult<Json<Value>> {
    Ok(Json(CollectorService::new(&appState, caller.getMember()).listBrowse().await?))
}

pub async fn publishBrowse(State(appState): State<AppState>, caller: CollectorMember, rawBody: Bytes) -> ApiResult<Json<Value>> {
    let request: BrowsePublicationRequest = parseJsonBody(&rawBody, ErrorMessage::InvalidPageAddress)?;
    let service = CollectorService::new(&appState, caller.getMember());
    let result = match (request.book, request.page) {
        (Some(book), None) => service.publishBrowseBook(&book).await?,
        (None, Some(page)) => service.publishBrowse(&page).await?,
        _ => return Err(ApiError::rejectInput(ErrorMessage::InvalidPageAddress)),
    };
    Ok(Json(result))
}

pub async fn withdrawBrowse(State(appState): State<AppState>, caller: CollectorMember, Path(diaryId): Path<String>) -> ApiResult<Json<Value>> {
    let diaryId = parseIdentifier(&diaryId)?;
    Ok(Json(CollectorService::new(&appState, caller.getMember()).withdrawBrowse(diaryId).await?))
}

pub async fn openDiary(State(appState): State<AppState>, caller: CollectorMember, Path(publicId): Path<String>) -> ApiResult<Json<Value>> {
    Ok(Json(CollectorService::new(&appState, caller.getMember()).openDiary(&publicId).await?))
}

pub async fn serveDiaryImage(State(appState): State<AppState>, caller: CollectorMember, Path((publicId, slotText)): Path<(String, String)>, Query(query): Query<ImageQuery>) -> ApiResult<Response> {
    let slot: i64 = slotText.parse().map_err(|_| ApiError::rejectInput(ErrorMessage::FormInvalid))?;
    let revision = parseIdentifier(query.revision.as_deref().unwrap_or_default())?;
    let picture = CollectorService::new(&appState, caller.getMember()).readDiaryImage(&publicId, slot, revision).await?;
    Ok(respondWithFile(picture))
}

pub async fn readDiaryGuestbook(State(appState): State<AppState>, caller: CollectorMember, Path(publicId): Path<String>) -> ApiResult<Json<Value>> {
    Ok(Json(CollectorService::new(&appState, caller.getMember()).readDiaryGuestbook(&publicId).await?))
}

/// `{note}` (trimmed, at most 300 characters; empty removes the note).
pub async fn writeDiaryGuestbook(State(appState): State<AppState>, caller: CollectorMember, Path(publicId): Path<String>, rawBody: Bytes) -> ApiResult<Json<Value>> {
    let request: GuestNoteRequest = parseJsonBody(&rawBody, ErrorMessage::FormInvalid)?;
    let note = request.note.trim();
    if note.chars().count() > SocialLimit::NoteCharacters.getCount() {
        return Err(ApiError::rejectInput(ErrorMessage::FormInvalid));
    }
    Ok(Json(CollectorService::new(&appState, caller.getMember()).writeDiaryGuestbook(&publicId, note).await?))
}

pub async fn readOwnGuestbook(State(appState): State<AppState>, caller: CollectorMember) -> ApiResult<Json<Value>> {
    Ok(Json(CollectorService::new(&appState, caller.getMember()).readOwnGuestbook().await?))
}

pub async fn listVisits(State(appState): State<AppState>, caller: CollectorMember) -> ApiResult<Json<Value>> {
    Ok(Json(CollectorService::new(&appState, caller.getMember()).listVisits().await?))
}

pub async fn listNearbyCollectors(State(appState): State<AppState>, caller: CollectorMember) -> ApiResult<Json<Value>> {
    Ok(Json(CollectorService::new(&appState, caller.getMember()).listNearbyCollectors().await?))
}
