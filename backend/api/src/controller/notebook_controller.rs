//! `/api/notebook/*` and `/api/diaries`: translates HTTP into NotebookService calls.

use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::Value;

use crate::controller::caller::ReadyCaller;
use crate::error::ApiResult;
use crate::service::NotebookService;
use crate::state::AppState;

#[derive(Deserialize)]
pub struct BookQuery {
    #[serde(default)]
    book: String,
}

#[derive(Deserialize)]
pub struct BookTitleRequest {
    #[serde(default)]
    title: String,
}

/// `GET /api/diaries`: the first editor's diaries (imported from the
/// Python API), newest first; the app reads them once for an empty page.
pub async fn listPrototypeDiaries(State(appState): State<AppState>, caller: ReadyCaller) -> ApiResult<Json<Value>> {
    let diaries = NotebookService::new(&appState, caller.getUser()).listPrototypeDiaries().await?;
    Ok(Json(diaries))
}

pub async fn listBooks(State(appState): State<AppState>, caller: ReadyCaller) -> ApiResult<Json<Value>> {
    let books = NotebookService::new(&appState, caller.getUser()).listBooks().await?;
    Ok(Json(books))
}

pub async fn createBook(State(appState): State<AppState>, caller: ReadyCaller, Json(request): Json<BookTitleRequest>) -> ApiResult<(StatusCode, Json<Value>)> {
    let createdBook = NotebookService::new(&appState, caller.getUser()).createBook(&request.title).await?;
    Ok((StatusCode::CREATED, Json(createdBook)))
}

pub async fn listPageKeys(State(appState): State<AppState>, caller: ReadyCaller, Query(query): Query<BookQuery>) -> ApiResult<Json<Value>> {
    let pageKeys = NotebookService::new(&appState, caller.getUser()).listPageKeys(&query.book).await?;
    Ok(Json(pageKeys))
}

pub async fn appendPage(State(appState): State<AppState>, caller: ReadyCaller, Query(query): Query<BookQuery>) -> ApiResult<(StatusCode, Json<Value>)> {
    let appendedPage = NotebookService::new(&appState, caller.getUser()).appendPage(&query.book).await?;
    Ok((StatusCode::CREATED, Json(appendedPage)))
}

pub async fn readPage(State(appState): State<AppState>, caller: ReadyCaller, Path(pageKey): Path<String>) -> ApiResult<Json<Value>> {
    let pageDocument = NotebookService::new(&appState, caller.getUser()).readPage(&pageKey).await?;
    Ok(Json(pageDocument))
}

/// Takes the raw body so the 512 KiB limit answers with the app's message.
pub async fn savePage(State(appState): State<AppState>, caller: ReadyCaller, Path(pageKey): Path<String>, rawBody: Bytes) -> ApiResult<Json<Value>> {
    let saved = NotebookService::new(&appState, caller.getUser()).savePage(&pageKey, &rawBody).await?;
    Ok(Json(saved))
}
