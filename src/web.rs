//! The HTTP API shared by every implementation in
//! <https://github.com/justincampbell/url-shorteners>.

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use serde::Deserialize;

use crate::Shortener;

const HOME_URL: &str = "https://github.com/justincampbell/url-shorteners";

type SharedShortener = Arc<Mutex<Shortener>>;

/// Builds the router with an empty shortener.
pub fn app() -> Router {
    Router::new()
        .route("/", get(home))
        .route("/shorten", get(shorten))
        .route("/{token}", get(expand))
        .with_state(SharedShortener::default())
}

#[derive(Deserialize)]
struct ShortenParams {
    url: Option<String>,
}

/// `GET /`: redirects to the project that lists every implementation.
async fn home() -> Response {
    found(HOME_URL)
}

/// `GET /shorten?url=<url>`: stores the URL and responds `201 Created` with
/// the token's path, or `400 Bad Request` if the URL is missing or blank.
async fn shorten(
    State(shortener): State<SharedShortener>,
    Query(params): Query<ShortenParams>,
) -> Response {
    let Some(url) = params.url.filter(|url| !url.trim().is_empty()) else {
        return StatusCode::BAD_REQUEST.into_response();
    };

    // A URL that can't go in a Location header could never be redirected to.
    if HeaderValue::from_str(&url).is_err() {
        return StatusCode::BAD_REQUEST.into_response();
    }

    let token = shortener.lock().unwrap().shorten(&url);

    (StatusCode::CREATED, format!("/{token}")).into_response()
}

/// `GET /<token>`: redirects to the URL for the token, or responds
/// `404 Not Found`.
async fn expand(State(shortener): State<SharedShortener>, Path(token): Path<String>) -> Response {
    match shortener.lock().unwrap().expand(&token) {
        Some(url) => found(url),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// A `302 Found` redirect. axum's `Redirect` only offers 303, 307 and 308.
fn found(url: &str) -> Response {
    (StatusCode::FOUND, [(header::LOCATION, url.to_owned())]).into_response()
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    use super::*;

    async fn get(app: &Router, uri: &str) -> Response {
        let request = Request::get(uri).body(Body::empty()).unwrap();
        app.clone().oneshot(request).await.unwrap()
    }

    async fn body(response: Response) -> String {
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        String::from_utf8(bytes.to_vec()).unwrap()
    }

    fn location(response: &Response) -> &str {
        response.headers()[header::LOCATION].to_str().unwrap()
    }

    #[tokio::test]
    async fn home_redirects_to_the_project() {
        let response = get(&app(), "/").await;

        assert_eq!(response.status(), StatusCode::FOUND);
        assert_eq!(location(&response), HOME_URL);
    }

    #[tokio::test]
    async fn shorten_responds_created_with_the_token_path() {
        let response = get(&app(), "/shorten?url=http://justincampbell.me").await;

        assert_eq!(response.status(), StatusCode::CREATED);
        assert_eq!(body(response).await, "/1");
    }

    #[tokio::test]
    async fn shorten_without_a_url_is_a_bad_request() {
        for uri in ["/shorten", "/shorten?url=", "/shorten?url=%20"] {
            let response = get(&app(), uri).await;

            assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{uri}");
        }
    }

    #[tokio::test]
    async fn shorten_rejects_a_url_that_cannot_be_redirected_to() {
        let response = get(&app(), "/shorten?url=http://a.example/%0Ab").await;

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn token_redirects_to_the_url() {
        let app = app();
        let path = body(get(&app, "/shorten?url=http://justincampbell.me").await).await;

        let response = get(&app, &path).await;

        assert_eq!(response.status(), StatusCode::FOUND);
        assert_eq!(location(&response), "http://justincampbell.me");
    }

    #[tokio::test]
    async fn shorten_decodes_the_url() {
        let app = app();
        let path = body(get(&app, "/shorten?url=http%3A%2F%2Fa.example%2F%3Fq%3D1").await).await;

        let response = get(&app, &path).await;

        assert_eq!(location(&response), "http://a.example/?q=1");
    }

    #[tokio::test]
    async fn unknown_token_is_not_found() {
        let response = get(&app(), "/nonexistent").await;

        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }
}
