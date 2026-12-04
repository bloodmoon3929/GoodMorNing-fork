//! Accepts an explicitly shared, finished free-use measurement.

use axum::{Json, extract::{Query, State}};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::constant::ErrorMessage;
use crate::controller::caller::ReadyCaller;
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StudySession {
    schema_version: u8,
    session_id: String,
    started_at: DateTime<Utc>,
    ended_at: DateTime<Utc>,
    storage_incomplete: bool,
    server_consent: bool,
    events: Vec<StudyEvent>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct StudyEvent {
    seq: usize,
    ts: DateTime<Utc>,
    t_session_ms: u64,
    screen: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    page: Option<u16>,
    event: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    target: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<EventData>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct EventData {
    #[serde(skip_serializing_if = "Option::is_none")]
    from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gesture: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    x_pct: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    y_pct: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    end_x_pct: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    end_y_pct: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    viewport_width: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    viewport_height: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    axis: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    direction: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    page: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pages: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    editing: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    element: Option<ElementData>,
    #[serde(skip_serializing_if = "Option::is_none")]
    method: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    route: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    duration_ms: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error_type: Option<String>,
}

/// The control under a tap: its role and, when it is one of the app's fixed
/// strings (checked in the app), its label.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ElementData {
    role: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    label: Option<String>,
}

const ELEMENT_ROLES: [&str; 7] = ["button", "text_field", "link", "slider", "toggle", "image", "tappable"];
const REQUEST_METHODS: [&str; 4] = ["GET", "PUT", "POST", "DELETE"];
const TASK_RESULTS: [&str; 3] = ["success", "failure", "cancelled"];
const LABEL_MAX_CHARS: usize = 80;
const ROUTE_MAX_CHARS: usize = 120;

pub async fn saveStudy(
    State(appState): State<AppState>, _caller: ReadyCaller, Json(session): Json<StudySession>,
) -> ApiResult<Json<Value>> {
    if !validSession(&session) {
        return Err(ApiError::rejectInput(ErrorMessage::FormInvalid));
    }
    let payload = serde_json::to_value(&session).map_err(|_| ApiError::reportFailure())?;
    let accepted = storeStudy(&appState, &session.session_id, payload).await?;
    if !accepted {
        return Err(ApiError::reportConflict(ErrorMessage::FormInvalid));
    }
    Ok(Json(json!({"saved": true})))
}

async fn storeStudy(appState: &AppState, id: &str, payload: Value) -> Result<bool, sqlx::Error> {
    let stored = sqlx::query(
        "INSERT INTO study_sessions(session_id, payload) VALUES ($1, $2)
         ON CONFLICT (session_id) DO UPDATE SET payload = EXCLUDED.payload
         WHERE study_sessions.payload = EXCLUDED.payload",
    )
    .bind(id)
    .bind(payload)
    .execute(appState.getDatabasePool()).await?;
    Ok(stored.rows_affected() == 1)
}

fn validSession(session: &StudySession) -> bool {
    session.schema_version == 1 && session.server_consent
        && validSessionId(&session.session_id)
        && session.ended_at >= session.started_at
        && session.events.len() <= 24_000
        && session.events.first().is_some_and(|event| event.event == "session_start")
        && (session.storage_incomplete || session.events.last().is_some_and(|event| event.event == "session_end"))
        && session.events.iter().enumerate().all(|(index, event)| validEvent(index, event))
}

fn validSessionId(id: &str) -> bool {
    id.split_once('-').is_some_and(|(time, random)| {
        time.len() == 13 && time.bytes().all(|byte| byte.is_ascii_digit())
            && !random.is_empty() && random.len() <= 10 && random.bytes().all(|byte| byte.is_ascii_digit())
    })
}

fn codeLabel(label: &str) -> bool {
    !label.is_empty() && label.len() <= 48
        && label.bytes().all(|byte| byte.is_ascii_lowercase() || byte == b'_')
}

fn validEvent(index: usize, event: &StudyEvent) -> bool {
    let knownType = matches!(
        event.event.as_str(), "session_start" | "session_resumed" | "session_end" | "screen_view" | "action" | "pointer" | "scroll"
            | "page_view" | "api" | "result" | "error"
    );
    knownType && event.seq == index + 1 && codeLabel(&event.screen)
        && event.target.as_deref().is_none_or(codeLabel)
        && event.data.as_ref().is_none_or(validEventData)
}

fn validEventData(data: &EventData) -> bool {
    [data.x_pct, data.y_pct, data.end_x_pct, data.end_y_pct]
        .iter().flatten().all(|&value| value <= 100)
        && data.from.as_deref().is_none_or(codeLabel)
        && data.kind.as_deref().is_none_or(|kind| matches!(kind, "" | "mouse" | "touch" | "pen"))
        && data.gesture.as_deref().is_none_or(|name| matches!(name, "tap" | "drag" | "cancelled"))
        && data.axis.as_deref().is_none_or(|axis| matches!(axis, "x" | "y"))
        && data.direction.as_deref().is_none_or(|name| matches!(name, "forward" | "backward"))
        && validOutcome(data)
        && data.element.as_ref().is_none_or(validElement)
}

fn validOutcome(data: &EventData) -> bool {
    data.method.as_deref().is_none_or(|method| REQUEST_METHODS.contains(&method))
        && data.route.as_deref().is_none_or(validRoute)
        && data.result.as_deref().is_none_or(|result| TASK_RESULTS.contains(&result))
        && data.reason.as_deref().is_none_or(codeLabel)
        && data.error_type.as_deref().is_none_or(codeLabel)
        && data.duration_ms.is_none_or(|duration| duration <= 600_000)
        && data.status.is_none_or(|status| status <= 599)
}

fn validRoute(route: &str) -> bool {
    route.starts_with('/') && route.len() <= ROUTE_MAX_CHARS
        && route.bytes().all(|byte| byte.is_ascii_lowercase() || matches!(byte, b'/' | b'_' | b'-' | b':'))
}

fn validElement(element: &ElementData) -> bool {
    ELEMENT_ROLES.contains(&element.role.as_str())
        && element.label.as_deref().is_none_or(|label| {
            !label.trim().is_empty() && label.chars().count() <= LABEL_MAX_CHARS && !label.chars().any(char::is_control)
        })
}

/// Most sessions one page of `GET /api/study/sessions` returns.
const STUDY_PAGE_LIMIT: i64 = 50;
/// Separates the receive time (microseconds) and session id in a cursor.
const STUDY_CURSOR_SEPARATOR: char = '.';

#[derive(Deserialize)]
pub struct StudyPageQuery {
    after: Option<String>,
    limit: Option<i64>,
}

type StudyRow = (String, i64, Value);

/// `GET /api/study/sessions?after=&limit=`: the shared measurements in
/// the order they arrived, for anyone (they hold no account, text, photo
/// or GPS data). `next` is the cursor of the following page, or null.
pub async fn listStudies(State(appState): State<AppState>, Query(query): Query<StudyPageQuery>) -> ApiResult<Json<Value>> {
    let cursor = readStudyCursor(query.after.as_deref())?;
    let pageLimit = query.limit.unwrap_or(STUDY_PAGE_LIMIT).clamp(1, STUDY_PAGE_LIMIT);
    let studyRows = fetchStudies(&appState, cursor, pageLimit).await.map_err(|_| ApiError::reportFailure())?;
    let nextCursor = studyRows.last().filter(|_| studyRows.len() as i64 == pageLimit).map(|(id, micros, _)| format!("{micros}{STUDY_CURSOR_SEPARATOR}{id}"));
    let studySessions: Vec<Value> = studyRows.into_iter().map(presentStudy).collect();
    Ok(Json(json!({"sessions": studySessions, "next": nextCursor})))
}

fn readStudyCursor(after: Option<&str>) -> ApiResult<(i64, String)> {
    let cursorText = match after {
        Some(cursorText) if !cursorText.is_empty() => cursorText,
        _ => return Ok((i64::MIN, String::new())),
    };
    let parsedCursor = cursorText.split_once(STUDY_CURSOR_SEPARATOR)
        .and_then(|(micros, id)| micros.parse::<i64>().ok().filter(|_| validSessionId(id)).map(|micros| (micros, id.to_owned())));
    parsedCursor.ok_or_else(|| ApiError::rejectInput(ErrorMessage::FormInvalid))
}

async fn fetchStudies(appState: &AppState, (afterMicros, afterId): (i64, String), pageLimit: i64) -> Result<Vec<StudyRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT session_id, (extract(epoch FROM received_at) * 1000000)::bigint AS micros, payload
         FROM study_sessions
         WHERE ((extract(epoch FROM received_at) * 1000000)::bigint, session_id) > ($1, $2)
         ORDER BY micros, session_id LIMIT $3",
    )
    .bind(afterMicros).bind(afterId).bind(pageLimit)
    .fetch_all(appState.getDatabasePool()).await
}

fn presentStudy((sessionId, receivedMicros, payload): StudyRow) -> Value {
    let receivedAt = DateTime::<Utc>::from_timestamp_micros(receivedMicros).map(|time| time.to_rfc3339());
    json!({"session_id": sessionId, "received_at": receivedAt, "session": payload})
}
