//! API catalogue (`GET /.well-known/api-catalog`) through the public client
//! against a local mock server.
//!
//! The fixture is a real response. Its `ETag` and `Cache-Control` values are
//! the ones the real API sent with it. The response has no release.

use std::time::Duration;

use smitebrain_api::{ApiCatalogRevalidated, Client, Error, ErrorCode};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const CATALOG: &str = include_str!("fixtures/api-catalog.json");
const ETAG: &str = "\"04c5e488f6203aa72eb2cdd470fb06be43f3e55f015ec42626871682005d9b8f\"";
const CONTENT_TYPE: &str =
    "application/linkset+json; profile=\"https://www.rfc-editor.org/info/rfc9727\"";

fn client_for(server: &MockServer) -> Client {
    Client::builder().base_url(server.uri()).build()
}

async fn serve(server: &MockServer) {
    Mock::given(method("GET"))
        .and(path("/.well-known/api-catalog"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("ETag", ETAG)
                .insert_header("Cache-Control", "public, max-age=300")
                .insert_header("RateLimit-Policy", "120;w=60")
                .set_body_raw(CATALOG, CONTENT_TYPE),
        )
        .mount(server)
        .await;
}

#[tokio::test]
async fn the_catalog_decodes_without_a_release() {
    let server = MockServer::start().await;
    serve(&server).await;

    let catalog = client_for(&server).api_catalog().await.expect("loads");

    assert_eq!(catalog.data.linkset.len(), 1);
    let entry = &catalog.data.linkset[0];
    assert_eq!(entry.anchor, "https://api.smitebrain.com");
    assert_eq!(
        entry.service_desc[0].href,
        "https://api.smitebrain.com/v1/openapi.json"
    );
    assert_eq!(entry.service_desc[0].media_type, None);
    assert_eq!(entry.service_doc[0].href, "https://api.smitebrain.com/docs");
    assert_eq!(
        entry.describedby[0].href,
        "https://api.smitebrain.com/llms.txt"
    );
    assert_eq!(
        entry.describedby[0].media_type.as_deref(),
        Some("text/plain")
    );
}

#[tokio::test]
async fn etag_cache_lifetime_and_rate_limit_policy_are_exposed() {
    let server = MockServer::start().await;
    serve(&server).await;

    let catalog = client_for(&server).api_catalog().await.unwrap();

    assert_eq!(catalog.etag.as_deref(), Some(ETAG));
    assert_eq!(catalog.cache_lifetime, Some(Duration::from_secs(300)));
    assert_eq!(catalog.rate_limit_policy.as_deref(), Some("120;w=60"));
}

#[tokio::test]
async fn revalidating_with_a_matching_etag_is_not_modified() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/.well-known/api-catalog"))
        .and(header("If-None-Match", ETAG))
        .respond_with(
            ResponseTemplate::new(304)
                .insert_header("ETag", ETAG)
                .insert_header("Cache-Control", "public, max-age=300")
                .insert_header("RateLimit-Policy", "120;w=60"),
        )
        .expect(1)
        .mount(&server)
        .await;

    let outcome = client_for(&server)
        .api_catalog()
        .if_none_match(ETAG)
        .await
        .expect("a 304 is not an error");

    let ApiCatalogRevalidated::NotModified(unchanged) = outcome else {
        panic!("a 304 should be not modified");
    };
    assert_eq!(unchanged.etag.as_deref(), Some(ETAG));
    assert_eq!(unchanged.cache_lifetime, Some(Duration::from_secs(300)));
    assert_eq!(unchanged.rate_limit_policy.as_deref(), Some("120;w=60"));
}

#[tokio::test]
async fn a_stale_etag_gets_the_fresh_catalog() {
    let server = MockServer::start().await;
    serve(&server).await;

    let outcome = client_for(&server)
        .api_catalog()
        .if_none_match("\"stale\"")
        .await
        .unwrap();

    let ApiCatalogRevalidated::Fresh(catalog) = outcome else {
        panic!("a 200 should be fresh");
    };
    assert_eq!(catalog.etag.as_deref(), Some(ETAG));
}

#[tokio::test]
async fn an_error_status_is_an_api_error_and_bad_json_is_a_decode_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/.well-known/api-catalog"))
        .respond_with(ResponseTemplate::new(200).set_body_raw("{}", CONTENT_TYPE))
        .mount(&server)
        .await;
    let error = client_for(&server).api_catalog().await.unwrap_err();
    assert!(matches!(error, Error::Decode(_)));

    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/.well-known/api-catalog"))
        .respond_with(ResponseTemplate::new(500).set_body_raw(
            r#"{"title":"Internal error","status":500,"code":"internal","detail":"x","retryable":false,"type":"https://api.smitebrain.com/docs/errors.md#internal"}"#,
            "application/problem+json",
        ))
        .mount(&server)
        .await;
    let error = client_for(&server).api_catalog().await.unwrap_err();
    assert_eq!(error.api().unwrap().code, ErrorCode::Internal);
}
