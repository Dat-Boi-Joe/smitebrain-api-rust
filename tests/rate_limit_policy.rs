//! The `RateLimit-Policy` header through the public client against a local
//! mock server. The API sends it on every response; the client hands it back
//! verbatim and never reads it as an error when it is missing.
//!
//! The value is the one the real API sent: `120;w=60`.

use smitebrain_api::{Client, GodsOptions, Revalidated};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const MANIFEST: &str = include_str!("fixtures/manifest.r1797556484-e85ff0bde96f4bb4.json");
const GODS: &str = include_str!("fixtures/gods.r1797556484-e85ff0bde96f4bb4.json");
const ICON: &[u8] = include_bytes!("fixtures/media-icon.synthetic.png");
const POLICY: &str = "120;w=60";
const ETAG: &str = "\"dcdb0b7ded1448b1731aeaf75e0fc40e51ee20785f924d27eabfdf176594cfe8\"";

fn client_for(server: &MockServer) -> Client {
    Client::builder().base_url(server.uri()).build()
}

async fn serve(server: &MockServer, route: &str, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path(route))
        .respond_with(response)
        .mount(server)
        .await;
}

#[tokio::test]
async fn a_response_carries_the_policy_verbatim() {
    let server = MockServer::start().await;
    serve(
        &server,
        "/v1",
        ResponseTemplate::new(200)
            .insert_header("RateLimit-Policy", POLICY)
            .set_body_raw(MANIFEST, "application/json"),
    )
    .await;

    let manifest = client_for(&server).manifest().await.unwrap();

    assert_eq!(manifest.rate_limit_policy.as_deref(), Some(POLICY));
}

#[tokio::test]
async fn another_endpoint_carries_it_too() {
    let server = MockServer::start().await;
    serve(
        &server,
        "/v1/gods",
        ResponseTemplate::new(200)
            .insert_header("RateLimit-Policy", POLICY)
            .set_body_raw(GODS, "application/json"),
    )
    .await;

    let gods = client_for(&server)
        .gods(GodsOptions::default())
        .await
        .unwrap();

    assert_eq!(gods.rate_limit_policy.as_deref(), Some(POLICY));
}

#[tokio::test]
async fn a_missing_header_is_none_and_not_an_error() {
    let server = MockServer::start().await;
    serve(
        &server,
        "/v1",
        ResponseTemplate::new(200).set_body_raw(MANIFEST, "application/json"),
    )
    .await;

    let manifest = client_for(&server).manifest().await.unwrap();

    assert_eq!(manifest.rate_limit_policy, None);
}

#[tokio::test]
async fn a_not_modified_outcome_carries_it() {
    let server = MockServer::start().await;
    serve(
        &server,
        "/v1",
        ResponseTemplate::new(304)
            .insert_header("ETag", ETAG)
            .insert_header("RateLimit-Policy", POLICY),
    )
    .await;

    let outcome = client_for(&server)
        .manifest()
        .if_none_match(ETAG)
        .await
        .unwrap();

    let Revalidated::NotModified(unchanged) = outcome else {
        panic!("a 304 should be not modified");
    };
    assert_eq!(unchanged.rate_limit_policy.as_deref(), Some(POLICY));
}

#[tokio::test]
async fn a_media_download_carries_it() {
    let server = MockServer::start().await;
    serve(
        &server,
        "/v1/media/gods/icons/achilles.png",
        ResponseTemplate::new(200)
            .insert_header("RateLimit-Policy", POLICY)
            .set_body_raw(ICON, "image/png"),
    )
    .await;

    let media = client_for(&server)
        .media(format!("{}/v1/media/gods/icons/achilles.png", server.uri()))
        .await
        .unwrap();

    assert_eq!(media.rate_limit_policy.as_deref(), Some(POLICY));
}
