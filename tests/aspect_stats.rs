//! Aspect stats through the public client against a local mock server.
//!
//! `stats-aspects.rank-master` is a real, untrimmed
//! `GET /v1/stats/aspects?rank=master` response recorded from release
//! `r1797556484-e85ff0bde96f4bb4`. The `ETag` and `Cache-Control` values are
//! the ones the real API sent with it.

use std::time::Duration;

use smitebrain_api::{
    AspectStatsOptions, AspectStatsOrder, Client, Rank, Revalidated, Role, RoleFilter, StatsWindow,
};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const ASPECTS: &str =
    include_str!("fixtures/stats-aspects.rank-master.r1797556484-e85ff0bde96f4bb4.json");
/// The release the fixture was recorded from.
const RELEASE: &str = "r1797556484-e85ff0bde96f4bb4";
/// The `ETag` header the real API sent with the body, quotes included.
const ASPECTS_ETAG: &str = "\"717e831de1f49e3cf8d8364e51577eb986e0c3a8056e17b01046696e6537cc21\"";
/// The `Cache-Control` header the real API sent with the body.
const CACHE_CONTROL: &str = "public, max-age=300";

const ASPECTS_PATH: &str = "/v1/stats/aspects";

fn client_for(server: &MockServer) -> Client {
    Client::builder().base_url(server.uri()).build()
}

/// A server that answers every GET with `body`, whatever the path, so that
/// tests can assert on the path the client chose.
async fn server_with(etag: &str, body: &str) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("ETag", etag)
                .insert_header("Cache-Control", CACHE_CONTROL)
                .set_body_raw(body, "application/json"),
        )
        .mount(&server)
        .await;
    server
}

async fn server_with_aspects() -> MockServer {
    server_with(ASPECTS_ETAG, ASPECTS).await
}

/// A server that answers like the real API: `304` with no body when
/// `If-None-Match` carries `etag`, the full `body` otherwise.
async fn revalidating_server(endpoint: &str, etag: &str, body: &str) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(endpoint))
        .and(header("If-None-Match", etag))
        .respond_with(
            ResponseTemplate::new(304)
                .insert_header("ETag", etag)
                .insert_header("Cache-Control", CACHE_CONTROL),
        )
        .with_priority(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(endpoint))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("ETag", etag)
                .insert_header("Cache-Control", CACHE_CONTROL)
                .set_body_raw(body, "application/json"),
        )
        .mount(&server)
        .await;
    server
}

/// The path and query string of the only request the server received.
async fn only_request(server: &MockServer) -> (String, Option<String>) {
    let requests = server.received_requests().await.expect("recording is on");
    assert_eq!(requests.len(), 1);
    let url = &requests[0].url;
    (url.path().to_owned(), url.query().map(str::to_owned))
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

#[tokio::test]
async fn aspect_stats_gives_each_aspects_record_next_to_the_gods_no_aspect_record() {
    let server = server_with_aspects().await;
    let client = client_for(&server);

    let response = client
        .aspect_stats(Rank::Master, AspectStatsOptions::default())
        .await
        .expect("aspect stats should load");

    let aspects = &response.data.aspects;
    assert_eq!(aspects.len(), 82);

    // The most used aspect comes first.
    let first = &aspects[0];
    assert_eq!(first.aspect, "aspect_54");
    assert_eq!(first.god, "god_25");
    assert_eq!(first.games, 119);
    assert_eq!(first.wins, 72);
    assert_eq!(first.win_rate, Some(0.605));
    assert_eq!(first.win_rate_lower_bound, Some(0.5152));
    assert_eq!(first.win_rate_upper_bound, Some(0.6883));
    assert_eq!(first.use_rate, Some(0.7083));
    assert_eq!(first.without_aspect.games, 49);
    assert_eq!(first.without_aspect.wins, 27);
    assert_eq!(first.without_aspect.win_rate, Some(0.551));
    assert_eq!(first.without_aspect.win_rate_lower_bound, Some(0.4131));
    assert_eq!(first.without_aspect.win_rate_upper_bound, Some(0.6815));
    assert_eq!(first.delta, Some(0.054));
    assert_eq!(first.excerpt, None);

    // An aspect that does worse than its god without it.
    let last = &aspects[81];
    assert_eq!(last.aspect, "aspect_10");
    assert_eq!(last.god, "god_42");
    assert_eq!(last.games, 1);
    assert_eq!(last.win_rate, Some(0.0));
    assert_eq!(last.without_aspect.games, 163);
    assert_eq!(last.delta, Some(-0.5706));

    let achilles = aspects
        .iter()
        .find(|row| row.god == "god_18")
        .expect("Achilles has an aspect");
    assert_eq!(achilles.aspect, "aspect_27");
    assert_eq!(achilles.without_aspect.games, 73);
    assert_eq!(achilles.delta, Some(0.1318));
}

#[tokio::test]
async fn aspect_stats_describes_its_cohort_threshold_count_and_names() {
    let server = server_with_aspects().await;
    let client = client_for(&server);

    let response = client
        .aspect_stats(Rank::Master, AspectStatsOptions::default())
        .await
        .expect("aspect stats should load");

    let data = &response.data;
    assert_eq!(data.computed_at.as_deref(), Some("2026-12-18T01:14:44Z"));
    let sample = data.sample.as_ref().expect("sample");
    assert_eq!(sample.matches, 2318);
    assert_eq!(sample.games, 13744);
    assert_eq!(sample.wins, 7147);
    assert_eq!(sample.win_rate, Some(0.52));
    assert_eq!(sample.players_per_match, 5.954);
    let count = data.count.as_ref().expect("count");
    assert_eq!(count.matched, 82);
    assert_eq!(count.returned, 82);
    // `most-used`, the default order, applies no games threshold.
    assert_eq!(data.min_games, Some(0));
    assert_eq!(data.names["aspect_54"], "Aspect of the Denmother");
    assert_eq!(data.names["god_25"], "Artio");
}

#[tokio::test]
async fn aspect_stats_response_carries_release_etag_and_cache_lifetime() {
    let server = server_with_aspects().await;
    let client = client_for(&server);

    let response = client
        .aspect_stats(Rank::Master, AspectStatsOptions::default())
        .await
        .expect("aspect stats should load");

    assert_eq!(response.release, RELEASE);
    assert_eq!(response.etag.as_deref(), Some(ASPECTS_ETAG));
    assert_eq!(response.cache_lifetime, Some(Duration::from_secs(300)));
}

#[tokio::test]
async fn aspect_stats_with_default_options_sends_only_the_required_rank() {
    let server = server_with_aspects().await;
    let client = client_for(&server);

    client
        .aspect_stats(Rank::Master, AspectStatsOptions::default())
        .await
        .expect("aspect stats should load");

    let (path, query) = only_request(&server).await;
    assert_eq!(path, ASPECTS_PATH);
    assert_eq!(query.as_deref(), Some("rank=master"));
}

#[tokio::test]
async fn aspect_stats_sends_every_option_with_the_value_the_api_documents() {
    let server = server_with_aspects().await;
    let client = client_for(&server);

    let options = AspectStatsOptions::new()
        .role(Role::Jungle)
        .window(StatsWindow::Days30)
        .god("Thor")
        .order(AspectStatsOrder::Best)
        .min_games(5)
        .limit(10)
        .release(RELEASE);
    client
        .aspect_stats(Rank::Demigod, options)
        .await
        .expect("aspect stats should load");

    let (path, query) = only_request(&server).await;
    assert_eq!(path, ASPECTS_PATH);
    assert_eq!(
        query.as_deref(),
        Some(
            "rank=demigod&role=jungle&window=30d&god=Thor&order=best&minGames=5&limit=10\
             &release=r1797556484-e85ff0bde96f4bb4"
        )
    );
}

#[tokio::test]
async fn aspect_stats_can_ask_for_a_gods_main_role_and_each_order() {
    let server = server_with_aspects().await;
    let client = client_for(&server);

    let options = AspectStatsOptions::new()
        .role(RoleFilter::Main)
        .god("Morgan Le Fay")
        .order(AspectStatsOrder::Worst);
    client
        .aspect_stats(Rank::Obsidian, options)
        .await
        .expect("aspect stats should load");

    let (_, query) = only_request(&server).await;
    assert_eq!(
        query.as_deref(),
        Some("rank=obsidian&role=main&god=Morgan+Le+Fay&order=worst")
    );
    assert_eq!(AspectStatsOrder::MostUsed.as_str(), "most-used");
    assert_eq!(AspectStatsOrder::Best.as_str(), "best");
    assert_eq!(AspectStatsOrder::Worst.as_str(), "worst");
}

#[tokio::test]
async fn aspect_stats_sends_a_prior_etag_and_reports_not_modified() {
    let server = revalidating_server(ASPECTS_PATH, ASPECTS_ETAG, ASPECTS).await;
    let client = client_for(&server);

    let outcome = client
        .aspect_stats(Rank::Master, AspectStatsOptions::default())
        .if_none_match(ASPECTS_ETAG)
        .await
        .expect("a 304 is not an error");

    let Revalidated::NotModified(not_modified) = outcome else {
        panic!("expected not modified, got {outcome:?}");
    };
    assert_eq!(not_modified.etag.as_deref(), Some(ASPECTS_ETAG));
    assert_eq!(not_modified.cache_lifetime, Some(Duration::from_secs(300)));
    assert_eq!(
        only_if_none_match(&server).await.as_deref(),
        Some(ASPECTS_ETAG)
    );
    let (path, query) = only_request(&server).await;
    assert_eq!(path, ASPECTS_PATH);
    assert_eq!(query.as_deref(), Some("rank=master"));
}

#[tokio::test]
async fn aspect_stats_with_a_stale_etag_returns_fresh_data() {
    let server = revalidating_server(ASPECTS_PATH, ASPECTS_ETAG, ASPECTS).await;
    let client = client_for(&server);

    let outcome = client
        .aspect_stats(Rank::Master, AspectStatsOptions::default())
        .if_none_match("\"stale\"")
        .await
        .expect("aspect stats should load");

    let Revalidated::Fresh(response) = outcome else {
        panic!("expected fresh data, got {outcome:?}");
    };
    assert_eq!(response.data.aspects.len(), 82);
    assert_eq!(response.etag.as_deref(), Some(ASPECTS_ETAG));
}

/// Hand-written body, not a recording: fields the API might add later must
/// not break decoding, and neither must the nulls its schema allows but the
/// recording never shows (an aspect or a no-aspect side without games), the
/// `excerpt` the schema lists, or a `meta` without the optional parts.
#[tokio::test]
async fn aspect_stats_tolerates_unknown_fields_nulls_and_a_bare_meta() {
    let body = r#"{
        "data": [{
            "aspect": "aspect_1000", "god": "god_1000", "games": 0, "wins": 0,
            "winRate": null, "winRateLowerBound": null, "winRateUpperBound": null,
            "useRate": null,
            "withoutAspect": {
                "games": 0, "wins": 0, "winRate": null,
                "winRateLowerBound": null, "winRateUpperBound": null,
                "aSideFieldFromTheFuture": true
            },
            "delta": null,
            "excerpt": "heals nearby allies",
            "aRowFieldFromTheFuture": {"x": 1}
        }],
        "meta": {
            "release": "r1797556484-e85ff0bde96f4bb4",
            "scope": {"aScopeFieldFromTheFuture": 1},
            "notes": [{"code": "a_code_from_the_future", "message": "Hello."}],
            "aMetaFieldFromTheFuture": [1, 2, 3]
        },
        "aNewTopLevelField": "ignored"
    }"#;
    let server = server_with("\"hand-written\"", body).await;
    let client = client_for(&server);

    let response = client
        .aspect_stats(Rank::Master, AspectStatsOptions::default())
        .await
        .expect("aspect stats should load");

    assert_eq!(response.release, RELEASE);
    let row = &response.data.aspects[0];
    assert_eq!(row.aspect, "aspect_1000");
    assert_eq!(row.games, 0);
    assert_eq!(row.win_rate, None);
    assert_eq!(row.win_rate_upper_bound, None);
    assert_eq!(row.use_rate, None);
    assert_eq!(row.without_aspect.games, 0);
    assert_eq!(row.without_aspect.win_rate, None);
    assert_eq!(row.delta, None);
    assert_eq!(row.excerpt.as_deref(), Some("heals nearby allies"));

    assert_eq!(response.data.computed_at, None);
    assert_eq!(response.data.sample, None);
    assert_eq!(response.data.count, None);
    assert_eq!(response.data.min_games, None);
    assert!(response.data.names.is_empty());
}
