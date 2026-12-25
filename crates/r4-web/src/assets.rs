use axum::{
    body::Body,
    http::{HeaderMap, HeaderValue, Method, StatusCode, Uri, header},
    response::{IntoResponse, Response},
};

include!(concat!(env!("OUT_DIR"), "/console_assets.rs"));

fn find_asset(path: &str) -> Option<&'static EmbeddedAsset> {
    ASSETS.iter().find(|asset| asset.path == path)
}

fn asset_response(asset: &'static EmbeddedAsset, include_body: bool) -> Response {
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(asset.content_type),
    );
    let cache = if asset.path.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "no-store"
    };
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    let body = if include_body {
        Body::from(asset.bytes)
    } else {
        Body::empty()
    };
    (headers, body).into_response()
}

pub async fn serve_index() -> Response {
    match find_asset("index.html") {
        Some(asset) => asset_response(asset, true),
        None => (StatusCode::INTERNAL_SERVER_ERROR, "console indisponible").into_response(),
    }
}

pub async fn spa_fallback(method: Method, uri: Uri) -> Response {
    if method != Method::GET && method != Method::HEAD {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    let include_body = method == Method::GET;
    let path = uri.path().trim_start_matches('/');
    if path == "api" || path.starts_with("api/") || path == "ws" {
        return crate::error::ApiError::not_found("route inconnue").into_response();
    }
    if path.is_empty() || path == "index.html" {
        return match find_asset("index.html") {
            Some(asset) => asset_response(asset, include_body),
            None => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        };
    }
    if let Some(asset) = find_asset(path) {
        return asset_response(asset, include_body);
    }
    if path.starts_with("assets/") || path.contains('.') {
        return StatusCode::NOT_FOUND.into_response();
    }
    match find_asset("index.html") {
        Some(asset) => asset_response(asset, include_body),
        None => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}
