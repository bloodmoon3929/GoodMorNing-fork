//! `/api/nearby/{start,update,watch,stop}`. Bodies are at most 1 KiB and
//! malformed ones are answered without echoing any value.

use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::Value;

use crate::constant::{ACCURACY_LIMIT_METERS, ErrorMessage, LATITUDE_LIMIT, LONGITUDE_LIMIT, RadarLimit};
use crate::controller::caller::RadarMember;
use crate::controller::request_body::RadarBody;
use crate::error::{ApiError, ApiResult};
use crate::model::RadarPosition;
use crate::service::RadarService;
use crate::service::radar_math::{isLeaseShape, isRevisionShape, roundCoordinate};
use crate::state::AppState;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConsentRequest {
    consent: bool,
    #[serde(default)]
    radar: bool,
    #[serde(default = "readDefaultDuration")]
    duration: i64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeaseRequest {
    lease: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WatchRequest {
    lease: String,
    #[serde(default)]
    revision: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocationRequest {
    lease: String,
    latitude: f64,
    longitude: f64,
    accuracy: f64,
}

fn readDefaultDuration() -> i64 {
    RadarLimit::DefaultDurationSeconds.getValue()
}

pub async fn startSharing(State(appState): State<AppState>, caller: RadarMember, body: RadarBody) -> ApiResult<Json<Value>> {
    let request: ConsentRequest = body.parseRequest()?;
    let consent = (request.consent, request.radar);
    Ok(Json(RadarService::new(&appState, caller.getMember()).startSharing(consent, request.duration).await?))
}

pub async fn updatePosition(State(appState): State<AppState>, caller: RadarMember, body: RadarBody) -> ApiResult<Json<Value>> {
    let request: LocationRequest = body.parseRequest()?;
    let (position, accuracy) = request.checkLocation()?;
    Ok(Json(RadarService::new(&appState, caller.getMember()).updatePosition(&request.lease, position, accuracy).await?))
}

pub async fn watchRadar(State(appState): State<AppState>, caller: RadarMember, body: RadarBody) -> ApiResult<Json<Value>> {
    let request: WatchRequest = body.parseRequest()?;
    if !isLeaseShape(&request.lease) || !isRevisionShape(&request.revision) {
        return Err(rejectRadarInput());
    }
    Ok(Json(RadarService::new(&appState, caller.getMember()).watchRadar(&request.lease, &request.revision).await?))
}

pub async fn stopSharing(State(appState): State<AppState>, caller: RadarMember, body: RadarBody) -> ApiResult<Json<Value>> {
    let request: LeaseRequest = body.parseRequest()?;
    if !isLeaseShape(&request.lease) {
        return Err(rejectRadarInput());
    }
    Ok(Json(RadarService::new(&appState, caller.getMember()).stopSharing(&request.lease).await?))
}

impl LocationRequest {
    /// Latitude ±90, longitude ±180, accuracy 0..=250 m, a well-formed
    /// lease; the position comes back rounded to three decimals.
    fn checkLocation(&self) -> ApiResult<(RadarPosition, f64)> {
        let withinRange = self.latitude.abs() <= LATITUDE_LIMIT
            && self.longitude.abs() <= LONGITUDE_LIMIT
            && (0.0..=ACCURACY_LIMIT_METERS).contains(&self.accuracy);
        if !withinRange || !isLeaseShape(&self.lease) {
            return Err(rejectRadarInput());
        }
        let position = RadarPosition::new(roundCoordinate(self.latitude), roundCoordinate(self.longitude));
        Ok((position, self.accuracy))
    }
}

fn rejectRadarInput() -> ApiError {
    ApiError::rejectInput(ErrorMessage::RadarLocationInvalid)
}
