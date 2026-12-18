//! Manifest fetch through the public client against a local mock server.
//!
//! The fixture is a real `GET /v1` response recorded from release
//! `r1797556484-e85ff0bde96f4bb4`.

use smitebrain_api::{Client, Error};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const MANIFEST: &str = include_str!("fixtures/manifest.r1797556484-e85ff0bde96f4bb4.json");
/// The release the fixture was recorded from.
const RELEASE: &str = "r1797556484-e85ff0bde96f4bb4";

fn client_for(server: &MockServer) -> Client {
    Client::builder().base_url(server.uri()).build()
}

async fn server_with_manifest() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(MANIFEST, "application/json"))
        .mount(&server)
        .await;
    server
}

#[tokio::test]
async fn manifest_reports_release_windows_bulk_urls_and_licence() {
    let server = server_with_manifest().await;
    let client = client_for(&server);

    let manifest = client.manifest().await.expect("manifest should load");

    assert_eq!(manifest.release, RELEASE);
    assert_eq!(manifest.current_patch, "ob50");

    let window_ids: Vec<&str> = manifest
        .scopes
        .windows
        .iter()
        .map(|w| w.id.as_str())
        .collect();
    assert_eq!(
        window_ids,
        [
            "current-patch",
            "ob50",
            "previous-patch",
            "ob49",
            "7d",
            "14d",
            "30d"
        ]
    );
    assert_eq!(manifest.scopes.windows[0].patch.as_deref(), Some("ob50"));
    assert_eq!(manifest.scopes.windows[4].patch, None);

    assert_eq!(
        manifest.bulk.gods,
        format!("https://api.smitebrain.com/v1/gods?release={RELEASE}")
    );
    assert_eq!(
        manifest.bulk.items,
        format!("https://api.smitebrain.com/v1/items?release={RELEASE}")
    );
    assert_eq!(
        manifest.bulk.god_details["master"]["jungle"],
        format!(
            "https://api.smitebrain.com/v1/stats/god-details?release={RELEASE}&rank=master&window=ob50&role=jungle"
        )
    );
    assert_eq!(
        manifest.bulk.recent_builds["demigod"],
        format!("https://api.smitebrain.com/v1/recent-builds?release={RELEASE}&rank=demigod")
    );

    assert_eq!(manifest.license.attribution, "Stats by smitebrain");
    assert!(manifest.license.stats.starts_with("CC BY 4.0"));
    assert_eq!(
        manifest.license.game_content,
        "Names, text and art © Hi-Rez Studios"
    );
}

#[tokio::test]
async fn base_url_override_tolerates_a_trailing_slash() {
    let server = server_with_manifest().await;
    let client = Client::builder()
        .base_url(format!("{}/", server.uri()))
        .build();

    let manifest = client.manifest().await.expect("manifest should load");

    assert_eq!(manifest.release, RELEASE);
}

#[tokio::test]
async fn a_non_success_status_is_reported_with_its_code() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&server)
        .await;
    let client = client_for(&server);

    let error = client.manifest().await.expect_err("a 500 should fail");

    assert!(matches!(error, Error::Status { status: 500 }), "{error:?}");
}

/// Hits the real API. Run with `cargo test -- --ignored`.
#[tokio::test]
#[ignore = "requires network access to api.smitebrain.com"]
async fn live_manifest_smoke_test() {
    let manifest = Client::new().manifest().await.expect("live manifest");

    assert!(!manifest.release.is_empty());
    assert!(!manifest.scopes.windows.is_empty());
}
