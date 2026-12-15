//! The HTTP API shared by every implementation in
//! <https://github.com/justincampbell/url-shorteners>.

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::rejection::PathRejection;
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
/// the token's path, or `400 Bad Request` if the URL is missing or blank, or
/// holds control characters, which can't be sent in a `Location` header.
async fn shorten(
    State(shortener): State<SharedShortener>,
    Query(params): Query<ShortenParams>,
) -> Response {
    let Some(url) = params.url.filter(|url| !url.trim().is_empty()) else {
        return StatusCode::BAD_REQUEST.into_response();
    };

    if HeaderValue::from_bytes(url.as_bytes()).is_err() {
        return StatusCode::BAD_REQUEST.into_response();
    }

    let token = shortener.lock().unwrap().shorten(&url);

    (StatusCode::CREATED, format!("/{token}")).into_response()
}

/// `GET /<token>`: redirects to the URL for the token, or responds
/// `404 Not Found`. A token that isn't valid UTF-8 can't exist, so it's a 404.
async fn expand(
    State(shortener): State<SharedShortener>,
    token: Result<Path<String>, PathRejection>,
) -> Response {
    let Ok(Path(token)) = token else {
        return StatusCode::NOT_FOUND.into_response();
    };

    match shortener.lock().unwrap().expand(&token) {
        Some(url) => found(url),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// A `302 Found` redirect. axum's `Redirect` only offers 303, 307 and 308,
/// and its `&str` conversion only allows ASCII, so the header is built here.
fn found(url: &str) -> Response {
    match HeaderValue::from_bytes(url.as_bytes()) {
        Ok(location) => (StatusCode::FOUND, [(header::LOCATION, location)]).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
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
        std::str::from_utf8(response.headers()[header::LOCATION].as_bytes()).unwrap()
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
    async fn each_shorten_gets_the_next_token() {
        let app = app();

        let first = get(&app, "/shorten?url=http://a.example").await;
        let second = get(&app, "/shorten?url=http://a.example").await;

        assert_eq!(body(first).await, "/1");
        assert_eq!(body(second).await, "/2");
    }

    #[tokio::test]
    async fn shorten_accepts_a_non_ascii_url() {
        let app = app();
        let path = body(get(&app, "/shorten?url=http://a.example/%C3%A9").await).await;

        let response = get(&app, &path).await;

        assert_eq!(response.status(), StatusCode::FOUND);
        assert_eq!(location(&response), "http://a.example/é");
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
        for uri in ["/nonexistent", "/%FF"] {
            let response = get(&app(), uri).await;

            assert_eq!(response.status(), StatusCode::NOT_FOUND, "{uri}");
        }
    }
}
