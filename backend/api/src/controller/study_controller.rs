//! Accepts an explicitly shared, finished free-use measurement.

use axum::{Json, extract::State};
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
}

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
}
