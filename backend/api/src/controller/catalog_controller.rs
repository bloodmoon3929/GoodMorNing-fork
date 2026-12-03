//! The catalog management page (`/api/admin/catalog/*`), the public
//! presentation list, and the Python admin console paths that were not
//! ported (answered 410: use the DB tools on the server PC).

use axum::Json;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::StatusCode;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::constant::ErrorMessage;
use crate::controller::caller::{RequestOrigin, SignedInCaller};
use crate::controller::request_body::parseJsonBody;
use crate::error::{ApiError, ApiResult};
use crate::model::{CatalogFilter, CatalogProductForm, CatalogRetireForm};
use crate::service::CatalogService;
use crate::state::AppState;

/// `POST /api/admin/catalog/access` → `{allowed}`.
pub async fn describeAccess(State(appState): State<AppState>, caller: SignedInCaller, origin: RequestOrigin) -> ApiResult<Json<Value>> {
    Ok(Json(CatalogService::new(&appState).describeAccess(caller.getUser(), origin.getOrigin()).await?))
}

/// `POST /api/admin/catalog/list` → `{items, more}`.
pub async fn listProducts(State(appState): State<AppState>, caller: SignedInCaller, origin: RequestOrigin, rawBody: Bytes) -> ApiResult<Json<Value>> {
    let catalogFilter: CatalogFilter = parseOptionalBody(&rawBody)?;
    Ok(Json(CatalogService::new(&appState).listProducts(caller.getUser(), origin.getOrigin(), &catalogFilter).await?))
}

/// `POST /api/admin/catalog/save` → the saved product.
pub async fn saveProduct(State(appState): State<AppState>, caller: SignedInCaller, origin: RequestOrigin, rawBody: Bytes) -> ApiResult<Json<Value>> {
    let productForm: CatalogProductForm = parseJsonBody(&rawBody, ErrorMessage::InputInvalid)?;
    Ok(Json(CatalogService::new(&appState).saveProduct(caller.getUser(), origin.getOrigin(), &productForm).await?))
}

/// `POST /api/admin/catalog/retire` → `{retired: true}`.
pub async fn retireProduct(State(appState): State<AppState>, caller: SignedInCaller, origin: RequestOrigin, rawBody: Bytes) -> ApiResult<Json<Value>> {
    let retireForm: CatalogRetireForm = parseJsonBody(&rawBody, ErrorMessage::InputInvalid)?;
    Ok(Json(CatalogService::new(&appState).retireProduct(caller.getUser(), origin.getOrigin(), &retireForm).await?))
}

/// `GET /api/presentation/catalog` (public).
pub async fn presentCatalog(State(appState): State<AppState>) -> ApiResult<Json<Value>> {
    Ok(Json(CatalogService::new(&appState).presentCatalog().await?))
}

/// The remote SQL console, approvals and catalog enrollment of the Python
/// API are not ported: 410 for every method.
pub async fn refuseRemovedAdmin() -> ApiError {
    ApiError::new(StatusCode::GONE, ErrorMessage::AdminConsoleRemoved)
}

/// An empty body means all defaults (the page always sends JSON).
fn parseOptionalBody<Body: DeserializeOwned + Default>(rawBody: &[u8]) -> ApiResult<Body> {
    if rawBody.is_empty() {
        return Ok(Body::default());
    }
    parseJsonBody(rawBody, ErrorMessage::InputInvalid)
}
