//! Binary responses for stored files: content type plus
//! `Cache-Control: private, no-store`.

use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use axum::response::{IntoResponse, Response};

use crate::constant::{ContentType, HeaderText};

pub fn respondWithFile((contentType, fileBytes): (ContentType, Vec<u8>)) -> Response {
    let responseHeaders = [
        (CONTENT_TYPE, contentType.getText()),
        (CACHE_CONTROL, HeaderText::PrivateNoStore.getText()),
    ];
    (responseHeaders, fileBytes).into_response()
}
