//! API home through the public client against a local mock server.
//!
//! The fixture is a real `GET /` response recorded from release
//! `r1797599548-5565b8c530ced61f`.

use smitebrain_api::{Client, HomeOptions, Revalidated};
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const HOME: &str = include_str!("fixtures/home.r1797599548-5565b8c530ced61f.json");
const RELEASE: &str = "r1797599548-5565b8c530ced61f";
const ETAG: &str = "\"2a43c55f3576e1bbb76363be7039c836f18ebf42f50b460955bc142502dae430\"";

fn client_for(server: &MockServer) -> Client {
    Client::builder().base_url(server.uri()).build()
}

#[tokio::test]
async fn home_reports_name_stability_start_and_links() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("ETag", ETAG)
                .insert_header("Cache-Control", "no-cache")
                .set_body_raw(HOME, "application/json"),
        )
        .mount(&server)
        .await;

    let home = client_for(&server)
        .home(HomeOptions::default())
        .await
        .expect("home should load");

    assert_eq!(home.release, RELEASE);
    assert_eq!(home.etag.as_deref(), Some(ETAG));
    assert_eq!(home.data.name, "smitebrain API");
    assert_eq!(home.data.stability, "beta");
    assert!(home.data.start.contains("llms.txt"));
    assert_eq!(home.data.links.manifest, "https://api.smitebrain.com/v1");
    assert_eq!(
        home.data.links.openapi,
        "https://api.smitebrain.com/v1/openapi.json"
    );
    assert_eq!(
        home.data.links.quick_start,
        "https://api.smitebrain.com/docs/quick-start.md"
    );
    assert_eq!(home.data.links.mcp, "https://api.smitebrain.com/mcp");
}

#[tokio::test]
async fn a_pinned_release_is_sent_as_the_release_parameter() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/"))
        .and(query_param("release", RELEASE))
        .respond_with(ResponseTemplate::new(200).set_body_raw(HOME, "application/json"))
        .expect(1)
        .mount(&server)
        .await;

    client_for(&server)
        .home(HomeOptions::new().release(RELEASE))
        .await
        .expect("pinned home should load");
}

#[tokio::test]
async fn revalidating_with_a_matching_etag_is_not_modified() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/"))
        .and(header("If-None-Match", ETAG))
        .respond_with(ResponseTemplate::new(304).insert_header("ETag", ETAG))
        .expect(1)
        .mount(&server)
        .await;

    let outcome = client_for(&server)
        .home(HomeOptions::default())
        .if_none_match(ETAG)
        .await
        .expect("a 304 is not an error");

    let Revalidated::NotModified(unchanged) = outcome else {
        panic!("a 304 should be not modified");
    };
    assert_eq!(unchanged.etag.as_deref(), Some(ETAG));
}
