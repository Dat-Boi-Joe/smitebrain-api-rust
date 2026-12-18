//! Conditional requests through the public client against a local mock
//! server: a prior `ETag` goes out as `If-None-Match`, and the answer is
//! either fresh data or a not-modified outcome.
//!
//! The fixtures are real responses recorded from release
//! `r1797556484-e85ff0bde96f4bb4`, and each `ETag` is the one the real API
//! sent with that body. The `304` the mock serves mirrors a real one: no
//! body, with the `ETag` and `Cache-Control` headers repeated.

use std::time::Duration;

use smitebrain_api::{Client, Error, GodStatsOptions, GodsOptions, Rank, Revalidated, Role};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const MANIFEST: &str = include_str!("fixtures/manifest.r1797556484-e85ff0bde96f4bb4.json");
const GODS: &str = include_str!("fixtures/gods.r1797556484-e85ff0bde96f4bb4.json");
const GOD_STATS: &str =
    include_str!("fixtures/stats-gods.rank-master.r1797556484-e85ff0bde96f4bb4.json");
/// The release the fixtures were recorded from.
const RELEASE: &str = "r1797556484-e85ff0bde96f4bb4";

/// The `ETag` headers the real API sent with each fixture, quotes included.
const MANIFEST_ETAG: &str = "\"dcdb0b7ded1448b1731aeaf75e0fc40e51ee20785f924d27eabfdf176594cfe8\"";
const GODS_ETAG: &str = "\"f2be40597d82375eb10cc89731eddf0a7b929b911613d5c456f2a10d25310b35\"";
const GOD_STATS_ETAG: &str = "\"9f2953fd0ab16c74cc5bd3605ec0b97f97d784c56de7032a30e03b8d6ef93453\"";
/// A real `ETag` for another resource, standing in for one the caller saved
/// before the data changed: it no longer matches.
const STALE_ETAG: &str = "\"69ecaf8616630e842f971f86fc1daa09816e49872e6cbccf50a8245c914a3733\"";

fn client_for(server: &MockServer) -> Client {
    Client::builder().base_url(server.uri()).build()
}

/// A server that answers like the real API: `304` with no body when
/// `If-None-Match` carries `etag`, the full `body` otherwise.
async fn revalidating_server(
    endpoint: &str,
    etag: &str,
    cache_control: &str,
    body: &str,
) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(endpoint))
        .and(header("If-None-Match", etag))
        .respond_with(
            ResponseTemplate::new(304)
                .insert_header("ETag", etag)
                .insert_header("Cache-Control", cache_control),
        )
        .with_priority(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(endpoint))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("ETag", etag)
                .insert_header("Cache-Control", cache_control)
                .set_body_raw(body, "application/json"),
        )
        .mount(&server)
        .await;
    server
}

/// The `If-None-Match` header of the only request the server received.
async fn only_if_none_match(server: &MockServer) -> Option<String> {
    let requests = server.received_requests().await.expect("recording is on");
    assert_eq!(requests.len(), 1);
    requests[0]
        .headers
        .get("if-none-match")
        .map(|value| value.to_str().expect("a text header").to_owned())
}

/// The path and query string of the only request the server received.
async fn only_request(server: &MockServer) -> (String, Option<String>) {
    let requests = server.received_requests().await.expect("recording is on");
    assert_eq!(requests.len(), 1);
    let url = &requests[0].url;
    (url.path().to_owned(), url.query().map(str::to_owned))
}

#[tokio::test]
async fn manifest_sends_the_prior_etag_and_reports_not_modified() {
    let server = revalidating_server("/v1", MANIFEST_ETAG, "no-cache", MANIFEST).await;
    let client = client_for(&server);

    let outcome = client
        .manifest()
        .if_none_match(MANIFEST_ETAG)
        .await
        .expect("a 304 is not an error");

    assert_eq!(
        only_if_none_match(&server).await.as_deref(),
        Some(MANIFEST_ETAG)
    );
    let Revalidated::NotModified(not_modified) = outcome else {
        panic!("expected not modified, got {outcome:?}");
    };
    assert_eq!(not_modified.etag.as_deref(), Some(MANIFEST_ETAG));
    assert_eq!(not_modified.cache_lifetime, Some(Duration::ZERO));
}

#[tokio::test]
async fn gods_sends_the_prior_etag_and_reports_not_modified() {
    let server = revalidating_server("/v1/gods", GODS_ETAG, "public, max-age=300", GODS).await;
    let client = client_for(&server);

    let outcome = client
        .gods(GodsOptions::new().release(RELEASE))
        .if_none_match(GODS_ETAG)
        .await
        .expect("a 304 is not an error");

    assert_eq!(
        only_if_none_match(&server).await.as_deref(),
        Some(GODS_ETAG)
    );
    // The options still travel with a conditional request.
    assert_eq!(
        only_request(&server).await,
        ("/v1/gods".to_owned(), Some(format!("release={RELEASE}")))
    );
    let Revalidated::NotModified(not_modified) = outcome else {
        panic!("expected not modified, got {outcome:?}");
    };
    assert_eq!(not_modified.etag.as_deref(), Some(GODS_ETAG));
    assert_eq!(not_modified.cache_lifetime, Some(Duration::from_secs(300)));
}

#[tokio::test]
async fn god_stats_sends_the_prior_etag_and_reports_not_modified() {
    let server = revalidating_server(
        "/v1/stats/gods",
        GOD_STATS_ETAG,
        "public, max-age=300",
        GOD_STATS,
    )
    .await;
    let client = client_for(&server);

    let outcome = client
        .god_stats(Rank::Master, GodStatsOptions::new().role(Role::Jungle))
        .if_none_match(GOD_STATS_ETAG)
        .await
        .expect("a 304 is not an error");

    assert_eq!(
        only_if_none_match(&server).await.as_deref(),
        Some(GOD_STATS_ETAG)
    );
    assert_eq!(
        only_request(&server).await,
        (
            "/v1/stats/gods".to_owned(),
            Some("rank=master&role=jungle".to_owned())
        )
    );
    let Revalidated::NotModified(not_modified) = outcome else {
        panic!("expected not modified, got {outcome:?}");
    };
    assert_eq!(not_modified.etag.as_deref(), Some(GOD_STATS_ETAG));
    assert_eq!(not_modified.cache_lifetime, Some(Duration::from_secs(300)));
}

#[tokio::test]
async fn manifest_with_a_stale_etag_returns_fresh_data_and_the_new_etag() {
    let server = revalidating_server("/v1", MANIFEST_ETAG, "no-cache", MANIFEST).await;
    let client = client_for(&server);

    let outcome = client
        .manifest()
        .if_none_match(STALE_ETAG)
        .await
        .expect("manifest should load");

    assert_eq!(
        only_if_none_match(&server).await.as_deref(),
        Some(STALE_ETAG)
    );
    let Revalidated::Fresh(response) = outcome else {
        panic!("expected fresh data, got {outcome:?}");
    };
    assert_eq!(response.etag.as_deref(), Some(MANIFEST_ETAG));
    assert_eq!(response.release, RELEASE);
    assert_eq!(response.data.current_patch, "ob50");
}

#[tokio::test]
async fn gods_with_a_stale_etag_returns_fresh_data_and_the_new_etag() {
    let server = revalidating_server("/v1/gods", GODS_ETAG, "public, max-age=300", GODS).await;
    let client = client_for(&server);

    let outcome = client
        .gods(GodsOptions::default())
        .if_none_match(STALE_ETAG)
        .await
        .expect("gods should load");

    let Revalidated::Fresh(response) = outcome else {
        panic!("expected fresh data, got {outcome:?}");
    };
    assert_eq!(response.etag.as_deref(), Some(GODS_ETAG));
    assert_eq!(response.cache_lifetime, Some(Duration::from_secs(300)));
    assert_eq!(response.release, RELEASE);
    assert!(response.data.iter().any(|god| god.name == "Thor"));
}

#[tokio::test]
async fn god_stats_with_a_stale_etag_returns_fresh_data_and_the_new_etag() {
    let server = revalidating_server(
        "/v1/stats/gods",
        GOD_STATS_ETAG,
        "public, max-age=300",
        GOD_STATS,
    )
    .await;
    let client = client_for(&server);

    let outcome = client
        .god_stats(Rank::Master, GodStatsOptions::default())
        .if_none_match(STALE_ETAG)
        .await
        .expect("god stats should load");

    let Revalidated::Fresh(response) = outcome else {
        panic!("expected fresh data, got {outcome:?}");
    };
    assert_eq!(response.etag.as_deref(), Some(GOD_STATS_ETAG));
    assert_eq!(response.release, RELEASE);
    assert_eq!(response.data.gods.len(), 98);
}

#[tokio::test]
async fn calls_without_an_etag_send_no_conditional_header() {
    let manifest = revalidating_server("/v1", MANIFEST_ETAG, "no-cache", MANIFEST).await;
    let gods = revalidating_server("/v1/gods", GODS_ETAG, "public, max-age=300", GODS).await;
    let god_stats = revalidating_server(
        "/v1/stats/gods",
        GOD_STATS_ETAG,
        "public, max-age=300",
        GOD_STATS,
    )
    .await;

    // Without an ETag the result is the plain response, as before.
    let response = client_for(&manifest).manifest().await.expect("manifest");
    assert_eq!(response.etag.as_deref(), Some(MANIFEST_ETAG));
    let response = client_for(&gods)
        .gods(GodsOptions::default())
        .await
        .expect("gods");
    assert_eq!(response.etag.as_deref(), Some(GODS_ETAG));
    let response = client_for(&god_stats)
        .god_stats(Rank::Master, GodStatsOptions::default())
        .await
        .expect("god stats");
    assert_eq!(response.etag.as_deref(), Some(GOD_STATS_ETAG));

    assert_eq!(only_if_none_match(&manifest).await, None);
    assert_eq!(only_if_none_match(&gods).await, None);
    assert_eq!(only_if_none_match(&god_stats).await, None);
}

#[tokio::test]
async fn requests_can_be_sent_from_a_spawned_task() {
    let server = revalidating_server("/v1", MANIFEST_ETAG, "no-cache", MANIFEST).await;
    let client = client_for(&server);

    let plain = tokio::spawn(client.manifest().into_future());
    let conditional = tokio::spawn(client.manifest().if_none_match(MANIFEST_ETAG).into_future());

    let plain = plain.await.expect("task ran").expect("manifest");
    assert_eq!(plain.release, RELEASE);
    let conditional = conditional.await.expect("task ran").expect("not an error");
    assert!(matches!(conditional, Revalidated::NotModified(_)));
}

#[tokio::test]
async fn an_error_status_on_a_conditional_request_is_still_an_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&server)
        .await;
    let client = client_for(&server);

    let error = client
        .manifest()
        .if_none_match(MANIFEST_ETAG)
        .await
        .expect_err("a 500 should fail");

    assert!(
        matches!(&error, Error::Api(api) if api.status == 500),
        "{error:?}"
    );
}
