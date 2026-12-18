//! Media download through the public client against a local mock server:
//! the client fetches exactly the URL it is given and hands back the bytes
//! with the content type, the `ETag` and the cache lifetime.
//!
//! The image fixture is a synthetic 4x4 PNG made for these tests, not game
//! art. The headers the mock serves with it are the ones the real API sent
//! with a god icon: `image/png`, a quoted `ETag` and a cache lifetime of a
//! day.

use std::time::Duration;

use smitebrain_api::{Client, Error, MediaRevalidated};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const ICON: &[u8] = include_bytes!("fixtures/media-icon.synthetic.png");
/// The path of a real god icon URL, as the god catalogue gives it.
const ICON_PATH: &str = "/v1/media/gods/icons/achilles.png";
/// The `ETag` the real API sent with a god icon, quotes included.
const ICON_ETAG: &str = "\"3bdea5f0eae64e87867a420489e670e69fe9e29147341e6d944395862b86d1b2\"";
/// A real `ETag` for another resource, standing in for one that no longer
/// matches.
const STALE_ETAG: &str = "\"69ecaf8616630e842f971f86fc1daa09816e49872e6cbccf50a8245c914a3733\"";
/// The API lets images be cached for a day.
const ICON_CACHE_CONTROL: &str = "public, max-age=86400";
const ONE_DAY: Duration = Duration::from_secs(86_400);

/// A client whose base URL is not the mock server, as in real use, where
/// the catalogue hands out absolute image URLs. Nothing listens on the
/// base URL, so a request built from it would fail.
fn client() -> Client {
    Client::builder().base_url("http://127.0.0.1:9").build()
}

/// The icon's absolute URL on `server`, standing in for a URL read from a
/// catalogue response.
fn icon_url(server: &MockServer) -> String {
    format!("{}{ICON_PATH}", server.uri())
}

/// A server that answers like the real API: `304` with no body when
/// `If-None-Match` carries the icon's `ETag`, the image otherwise.
async fn icon_server() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(ICON_PATH))
        .and(header("If-None-Match", ICON_ETAG))
        .respond_with(
            ResponseTemplate::new(304)
                .insert_header("ETag", ICON_ETAG)
                .insert_header("Cache-Control", ICON_CACHE_CONTROL),
        )
        .with_priority(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(ICON_PATH))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("ETag", ICON_ETAG)
                .insert_header("Cache-Control", ICON_CACHE_CONTROL)
                .set_body_raw(ICON, "image/png"),
        )
        .mount(&server)
        .await;
    server
}

#[tokio::test]
async fn media_returns_the_bytes_content_type_and_etag() {
    let server = icon_server().await;

    let media = client()
        .media(icon_url(&server))
        .await
        .expect("the image downloads");

    assert_eq!(media.bytes, ICON);
    assert_eq!(media.content_type.as_deref(), Some("image/png"));
    assert_eq!(media.etag.as_deref(), Some(ICON_ETAG));
    assert_eq!(media.cache_lifetime, Some(ONE_DAY));
}

#[tokio::test]
async fn media_requests_exactly_the_url_it_was_given() {
    let server = icon_server().await;
    let url = icon_url(&server);

    client().media(&url).await.expect("the image downloads");

    let requests = server.received_requests().await.expect("recording is on");
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].url.path(), ICON_PATH);
    assert_eq!(requests[0].url.query(), None);
    assert_eq!(requests[0].headers.get("if-none-match"), None);
}

#[tokio::test]
async fn media_keeps_a_query_string_the_url_carries() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(ICON, "image/png"))
        .mount(&server)
        .await;
    let url = format!("{}/v1/media/items/icons/adroit-ring.png?v=2", server.uri());

    client().media(&url).await.expect("the image downloads");

    let requests = server.received_requests().await.expect("recording is on");
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests[0].url.path(),
        "/v1/media/items/icons/adroit-ring.png"
    );
    assert_eq!(requests[0].url.query(), Some("v=2"));
}

#[tokio::test]
async fn media_identifies_the_client_with_its_user_agent() {
    let server = icon_server().await;

    client()
        .media(icon_url(&server))
        .await
        .expect("the image downloads");

    let requests = server.received_requests().await.expect("recording is on");
    let user_agent = requests[0]
        .headers
        .get("user-agent")
        .expect("a user agent is sent")
        .to_str()
        .expect("a text header");
    assert_eq!(user_agent, smitebrain_api::DEFAULT_USER_AGENT);
}

#[tokio::test]
async fn a_matching_etag_is_sent_and_comes_back_as_not_modified() {
    let server = icon_server().await;

    let outcome = client()
        .media(icon_url(&server))
        .if_none_match(ICON_ETAG)
        .await
        .expect("a 304 is not an error");

    let MediaRevalidated::NotModified(not_modified) = outcome else {
        panic!("expected not modified, got {outcome:?}");
    };
    assert_eq!(not_modified.etag.as_deref(), Some(ICON_ETAG));
    assert_eq!(not_modified.cache_lifetime, Some(ONE_DAY));

    let requests = server.received_requests().await.expect("recording is on");
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].url.path(), ICON_PATH);
    let sent = requests[0]
        .headers
        .get("if-none-match")
        .expect("the etag is sent")
        .to_str()
        .expect("a text header");
    assert_eq!(sent, ICON_ETAG);
}

#[tokio::test]
async fn an_etag_that_no_longer_matches_comes_back_as_the_fresh_image() {
    let server = icon_server().await;

    let outcome = client()
        .media(icon_url(&server))
        .if_none_match(STALE_ETAG)
        .await
        .expect("the image downloads");

    let MediaRevalidated::Fresh(media) = outcome else {
        panic!("expected a fresh image, got {outcome:?}");
    };
    assert_eq!(media.bytes, ICON);
    assert_eq!(media.content_type.as_deref(), Some("image/png"));
    assert_eq!(media.etag.as_deref(), Some(ICON_ETAG));
    assert_eq!(media.cache_lifetime, Some(ONE_DAY));
}

/// The API answers an unknown image like any unknown record: `404` with a
/// problem document, which is JSON and not an image.
async fn not_found_server() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(
            ResponseTemplate::new(404)
                .insert_header("Cache-Control", "no-store")
                .set_body_raw(
                    r#"{"title":"Not found","status":404,"code":"not_found","detail":"No image matches.","suggestions":[],"retryable":false,"type":"https://api.smitebrain.com/docs/errors.md#not-found"}"#,
                    "application/problem+json; charset=utf-8",
                ),
        )
        .mount(&server)
        .await;
    server
}

#[tokio::test]
async fn an_image_that_does_not_exist_is_a_status_error() {
    let server = not_found_server().await;
    let url = format!("{}/v1/media/gods/icons/nobody.png", server.uri());

    let error = client()
        .media(&url)
        .await
        .expect_err("a missing image is an error");
    assert!(
        matches!(&error, Error::Api(api) if api.status == 404),
        "got {error:?}"
    );

    let error = client()
        .media(&url)
        .if_none_match(ICON_ETAG)
        .await
        .expect_err("a missing image is an error when revalidating too");
    assert!(
        matches!(&error, Error::Api(api) if api.status == 404),
        "got {error:?}"
    );
}

#[tokio::test]
async fn a_url_that_is_not_absolute_is_an_error_and_sends_nothing() {
    let server = icon_server().await;
    // Even with the server as the base URL, a bare path is not resolved
    // against it: media URLs are never constructed.
    let client = Client::builder().base_url(server.uri()).build();

    let error = client
        .media(ICON_PATH)
        .await
        .expect_err("a relative URL cannot be requested");
    assert!(matches!(error, Error::Transport(_)), "got {error:?}");

    let requests = server.received_requests().await.expect("recording is on");
    assert!(requests.is_empty());
}
