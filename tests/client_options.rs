//! Client construction options through the public client against a local
//! mock server: the User-Agent the server receives, and a caller-supplied
//! `reqwest` client.
//!
//! The fixture is a real `GET /v1` response recorded from release
//! `r1797556484-e85ff0bde96f4bb4`.

use std::time::Duration;

use smitebrain_api::{Client, ClientBuilder, DEFAULT_USER_AGENT, Error};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const MANIFEST: &str = include_str!("fixtures/manifest.r1797556484-e85ff0bde96f4bb4.json");

async fn server_with_manifest() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(MANIFEST, "application/json"))
        .mount(&server)
        .await;
    server
}

/// Fetch the manifest with the configured client and return the value of
/// `header` on the one request the server received.
async fn received_header(
    server: &MockServer,
    builder: ClientBuilder,
    header: &str,
) -> Option<String> {
    let client = builder.base_url(server.uri()).build();
    client.manifest().await.expect("manifest should load");

    let requests = server.received_requests().await.expect("recording is on");
    assert_eq!(requests.len(), 1);
    let values: Vec<_> = requests[0].headers.get_all(header).iter().collect();
    assert!(values.len() <= 1, "{header} was sent more than once");
    values
        .first()
        .map(|value| value.to_str().expect("a text header").to_owned())
}

#[tokio::test]
async fn default_user_agent_names_the_crate_its_version_and_its_repository() {
    let server = server_with_manifest().await;

    let user_agent = received_header(&server, Client::builder(), "user-agent")
        .await
        .expect("a User-Agent should be sent");

    assert_eq!(
        user_agent,
        format!(
            "smitebrain-api/{} (+https://github.com/Dat-Boi-Joe/smitebrain-api-rust)",
            env!("CARGO_PKG_VERSION")
        )
    );
    assert_eq!(user_agent, DEFAULT_USER_AGENT);
}

#[tokio::test]
async fn application_suffix_is_appended_to_the_crate_identification() {
    let server = server_with_manifest().await;
    let builder = Client::builder().user_agent_suffix("my-tier-list/1.2 (+https://example.com)");

    let user_agent = received_header(&server, builder, "user-agent").await;

    assert_eq!(
        user_agent,
        Some(format!(
            "{DEFAULT_USER_AGENT} my-tier-list/1.2 (+https://example.com)"
        ))
    );
}

#[tokio::test]
async fn an_empty_suffix_leaves_the_default_user_agent() {
    let server = server_with_manifest().await;
    let builder = Client::builder().user_agent_suffix("   ");

    let user_agent = received_header(&server, builder, "user-agent").await;

    assert_eq!(user_agent.as_deref(), Some(DEFAULT_USER_AGENT));
}

#[tokio::test]
async fn characters_a_header_cannot_carry_are_dropped_from_the_suffix() {
    let server = server_with_manifest().await;
    let builder = Client::builder().user_agent_suffix(" my-app/1.0\r\nX-Injected: yes\u{e9} ");

    let user_agent = received_header(&server, builder, "user-agent").await;

    assert_eq!(
        user_agent,
        Some(format!("{DEFAULT_USER_AGENT} my-app/1.0X-Injected: yes"))
    );
    let requests = server.received_requests().await.expect("recording is on");
    assert!(!requests[0].headers.contains_key("x-injected"));
}

#[tokio::test]
async fn requests_go_through_a_caller_supplied_reqwest_client() {
    let server = server_with_manifest().await;
    let mut headers = reqwest::header::HeaderMap::new();
    headers.insert(
        "x-from-my-client",
        reqwest::header::HeaderValue::from_static("yes"),
    );
    let http = reqwest::Client::builder()
        .default_headers(headers)
        .build()
        .expect("a reqwest client");
    let builder = Client::builder().http_client(http);

    let marker = received_header(&server, builder, "x-from-my-client").await;

    assert_eq!(marker.as_deref(), Some("yes"));
}

#[tokio::test]
async fn a_caller_supplied_clients_timeout_applies() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_raw(MANIFEST, "application/json")
                .set_delay(Duration::from_secs(30)),
        )
        .mount(&server)
        .await;
    let http = reqwest::Client::builder()
        .timeout(Duration::from_millis(100))
        .build()
        .expect("a reqwest client");
    let client = Client::builder()
        .base_url(server.uri())
        .http_client(http)
        .build();

    let error = client.manifest().await.expect_err("the request times out");

    match error {
        Error::Transport(source) => assert!(source.is_timeout(), "{source:?}"),
        other => panic!("expected a transport error, got {other:?}"),
    }
}

#[tokio::test]
async fn crate_user_agent_is_sent_through_a_caller_supplied_client() {
    let server = server_with_manifest().await;
    let http = reqwest::Client::builder()
        .user_agent("someone-elses-agent/9.9")
        .build()
        .expect("a reqwest client");
    let builder = Client::builder()
        .http_client(http)
        .user_agent_suffix("my-app/1.0");

    let user_agent = received_header(&server, builder, "user-agent").await;

    assert_eq!(user_agent, Some(format!("{DEFAULT_USER_AGENT} my-app/1.0")));
}
