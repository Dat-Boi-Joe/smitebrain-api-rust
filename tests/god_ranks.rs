//! One god's stats by rank band through the public client against a local
//! mock server.
//!
//! `stats-god-ranks.god_18` is a real, untrimmed
//! `GET /v1/stats/gods/god_18/ranks` response recorded from release
//! `r1797556484-e85ff0bde96f4bb4`. The `ETag` and `Cache-Control` values are
//! the ones the real API sent with it.

use std::time::Duration;

use smitebrain_api::{
    Client, GodRankStatsOptions, Rank, RankBand, Revalidated, Role, RoleFilter, StatsWindow,
};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const GOD_RANKS: &str =
    include_str!("fixtures/stats-god-ranks.god_18.r1797556484-e85ff0bde96f4bb4.json");
/// The release the fixture was recorded from.
const RELEASE: &str = "r1797556484-e85ff0bde96f4bb4";
/// The `ETag` header the real API sent with the body, quotes included.
const GOD_RANKS_ETAG: &str = "\"877d2987960cc1ed063346131532def3ede8d72a5358de7bef5b6e2cca1198d8\"";
/// The `Cache-Control` header the real API sent with the body.
const CACHE_CONTROL: &str = "public, max-age=300";

const GOD_RANKS_PATH: &str = "/v1/stats/gods/god_18/ranks";

fn client_for(server: &MockServer) -> Client {
    Client::builder().base_url(server.uri()).build()
}

/// A server that answers every GET with `body`, whatever the path, so that
/// tests can assert on the path the client chose.
async fn server_with(body: &str) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("ETag", GOD_RANKS_ETAG)
                .insert_header("Cache-Control", CACHE_CONTROL)
                .set_body_raw(body, "application/json"),
        )
        .mount(&server)
        .await;
    server
}

/// A server that answers like the real API: `304` with no body when
/// `If-None-Match` carries the fixture's `ETag`, the full body otherwise.
async fn revalidating_server() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(GOD_RANKS_PATH))
        .and(header("If-None-Match", GOD_RANKS_ETAG))
        .respond_with(
            ResponseTemplate::new(304)
                .insert_header("ETag", GOD_RANKS_ETAG)
                .insert_header("Cache-Control", CACHE_CONTROL),
        )
        .with_priority(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(GOD_RANKS_PATH))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("ETag", GOD_RANKS_ETAG)
                .insert_header("Cache-Control", CACHE_CONTROL)
                .set_body_raw(GOD_RANKS, "application/json"),
        )
        .mount(&server)
        .await;
    server
}

/// The path and query string of the only request the server received. The
/// path is as it went over the wire, percent-encoding included.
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
async fn god_rank_stats_gives_the_gods_win_rate_in_each_sr_band() {
    let server = server_with(GOD_RANKS).await;
    let client = client_for(&server);

    let ranks = client
        .god_rank_stats("god_18", GodRankStatsOptions::default())
        .await
        .expect("rank stats should load")
        .data;

    assert_eq!(ranks.god, "god_18");
    assert_eq!(ranks.bands.len(), 3);

    let obsidian = &ranks.bands[0];
    assert_eq!(obsidian.band, RankBand::ObsidianOnly);
    assert_eq!((obsidian.min_sr, obsidian.max_sr), (3800, Some(4399)));
    assert_eq!((obsidian.games, obsidian.wins), (64, 32));
    assert_eq!(obsidian.win_rate, Some(0.5));
    assert_eq!(obsidian.win_rate_lower_bound, Some(0.381));
    assert_eq!(obsidian.win_rate_upper_bound, Some(0.619));

    let master = &ranks.bands[1];
    assert_eq!(master.band, RankBand::MasterOnly);
    assert_eq!((master.min_sr, master.max_sr), (4400, Some(4999)));
    assert_eq!((master.games, master.wins), (47, 23));
    assert_eq!(master.win_rate, Some(0.4894));

    // The top band has no upper SR limit.
    let demigod = &ranks.bands[2];
    assert_eq!(demigod.band, RankBand::DemigodPlus);
    assert_eq!((demigod.min_sr, demigod.max_sr), (5000, None));
    assert_eq!((demigod.games, demigod.wins), (42, 23));
    assert_eq!(demigod.win_rate, Some(0.5476));
    assert_eq!(demigod.win_rate_lower_bound, Some(0.3995));
    assert_eq!(demigod.win_rate_upper_bound, Some(0.6878));

    // Too few games in the end bands for the API to compare them.
    assert_eq!(ranks.band_delta, None);
}

#[tokio::test]
async fn god_rank_stats_gives_the_gods_results_at_each_rank_floor() {
    let server = server_with(GOD_RANKS).await;
    let client = client_for(&server);

    let ranks = client
        .god_rank_stats("god_18", GodRankStatsOptions::default())
        .await
        .expect("rank stats should load")
        .data;

    assert_eq!(ranks.floors.len(), 3);

    let obsidian = &ranks.floors[0];
    assert_eq!(obsidian.rank.id, "obsidian");
    assert_eq!(obsidian.rank.id, Rank::Obsidian.as_str());
    assert_eq!(obsidian.rank.min_sr, 3800);
    assert_eq!((obsidian.games, obsidian.wins), (153, 78));
    assert_eq!(obsidian.win_rate, Some(0.5098));
    assert_eq!(obsidian.win_rate_lower_bound, Some(0.4313));
    assert_eq!(obsidian.win_rate_upper_bound, Some(0.5878));
    assert_eq!(obsidian.pick_rate, Some(0.0336));

    let master = &ranks.floors[1];
    assert_eq!(
        (master.rank.id.as_str(), master.rank.min_sr),
        ("master", 4400)
    );
    assert_eq!((master.games, master.wins), (89, 46));
    assert_eq!(master.pick_rate, Some(0.0386));

    let demigod = &ranks.floors[2];
    assert_eq!(
        (demigod.rank.id.as_str(), demigod.rank.min_sr),
        ("demigod", 5000)
    );
    assert_eq!((demigod.games, demigod.wins), (42, 23));
    assert_eq!(demigod.win_rate, Some(0.5476));
    assert_eq!(demigod.pick_rate, Some(0.0327));
}

#[tokio::test]
async fn god_rank_stats_describe_the_cohort_at_each_rank_floor() {
    let server = server_with(GOD_RANKS).await;
    let client = client_for(&server);

    let ranks = client
        .god_rank_stats("god_18", GodRankStatsOptions::default())
        .await
        .expect("rank stats should load")
        .data;

    assert_eq!(ranks.computed_at.as_deref(), Some("2026-12-18T01:14:44Z"));

    let sample = ranks.sample.expect("sample");
    assert_eq!(sample.obsidian.matches, 4547);
    assert_eq!(sample.obsidian.games, 27802);
    assert_eq!(sample.obsidian.wins, 14421);
    assert_eq!(sample.obsidian.win_rate, Some(0.5187));
    assert_eq!(sample.obsidian.players_per_match, 6.112);
    assert_eq!(sample.master.matches, 2318);
    assert_eq!(sample.master.games, 13744);
    assert_eq!(sample.demigod.matches, 1281);
    assert_eq!(sample.demigod.games, 6089);
    assert_eq!(sample.demigod.players_per_match, 4.742);
    assert_eq!(sample.for_rank(Rank::Master).games, 13744);
    assert_eq!(sample.for_rank(Rank::Obsidian).games, 27802);
    assert_eq!(sample.for_rank(Rank::Demigod).games, 6089);

    assert_eq!(ranks.names.len(), 1);
    assert_eq!(ranks.names["god_18"], "Achilles");
}

#[tokio::test]
async fn god_rank_stats_response_carries_release_etag_and_cache_lifetime() {
    let server = server_with(GOD_RANKS).await;
    let client = client_for(&server);

    let response = client
        .god_rank_stats("god_18", GodRankStatsOptions::default())
        .await
        .expect("rank stats should load");

    assert_eq!(response.release, RELEASE);
    assert_eq!(response.etag.as_deref(), Some(GOD_RANKS_ETAG));
    assert_eq!(response.cache_lifetime, Some(Duration::from_secs(300)));
}

#[tokio::test]
async fn god_rank_stats_with_default_options_sends_no_query() {
    let server = server_with(GOD_RANKS).await;
    let client = client_for(&server);

    client
        .god_rank_stats("god_18", GodRankStatsOptions::default())
        .await
        .expect("rank stats should load");

    let (path, query) = only_request(&server).await;
    assert_eq!(path, GOD_RANKS_PATH);
    assert_eq!(query, None);
}

#[tokio::test]
async fn god_rank_stats_sends_every_option_with_the_value_the_api_documents() {
    let server = server_with(GOD_RANKS).await;
    let client = client_for(&server);
    let options = GodRankStatsOptions::new()
        .role(Role::Jungle)
        .window(StatsWindow::Days30)
        .release(RELEASE);

    client
        .god_rank_stats("god_18", options)
        .await
        .expect("rank stats should load");

    let (path, query) = only_request(&server).await;
    assert_eq!(path, GOD_RANKS_PATH);
    assert_eq!(
        query.as_deref(),
        Some("role=jungle&window=30d&release=r1797556484-e85ff0bde96f4bb4")
    );
}

#[tokio::test]
async fn god_rank_stats_can_ask_for_the_gods_main_role_and_one_patch() {
    let server = server_with(GOD_RANKS).await;
    let client = client_for(&server);
    let options = GodRankStatsOptions::new()
        .role(RoleFilter::Main)
        .window(StatsWindow::Patch("ob49".to_owned()));

    client
        .god_rank_stats("god_18", options)
        .await
        .expect("rank stats should load");

    let (_, query) = only_request(&server).await;
    assert_eq!(query.as_deref(), Some("role=main&window=ob49"));
}

#[tokio::test]
async fn god_rank_stats_puts_a_name_in_the_path_as_one_encoded_segment() {
    let server = server_with(GOD_RANKS).await;
    let client = client_for(&server);

    client
        .god_rank_stats("Hua Mulan/?", GodRankStatsOptions::default())
        .await
        .expect("rank stats should load");

    let (path, query) = only_request(&server).await;
    assert_eq!(path, "/v1/stats/gods/Hua%20Mulan%2F%3F/ranks");
    assert_eq!(query, None);
}

#[tokio::test]
async fn god_rank_stats_sends_a_prior_etag_and_reports_not_modified() {
    let server = revalidating_server().await;
    let client = client_for(&server);

    let outcome = client
        .god_rank_stats("god_18", GodRankStatsOptions::default())
        .if_none_match(GOD_RANKS_ETAG)
        .await
        .expect("a 304 is not an error");

    let Revalidated::NotModified(not_modified) = outcome else {
        panic!("expected not modified, got {outcome:?}");
    };
    assert_eq!(not_modified.etag.as_deref(), Some(GOD_RANKS_ETAG));
    assert_eq!(not_modified.cache_lifetime, Some(Duration::from_secs(300)));
    assert_eq!(
        only_if_none_match(&server).await.as_deref(),
        Some(GOD_RANKS_ETAG)
    );
    let (path, query) = only_request(&server).await;
    assert_eq!(path, GOD_RANKS_PATH);
    assert_eq!(query, None);
}

#[tokio::test]
async fn god_rank_stats_with_a_stale_etag_returns_fresh_data() {
    let server = revalidating_server().await;
    let client = client_for(&server);

    let outcome = client
        .god_rank_stats("god_18", GodRankStatsOptions::default())
        .if_none_match("\"stale\"")
        .await
        .expect("rank stats should load");

    let Revalidated::Fresh(response) = outcome else {
        panic!("expected fresh data, got {outcome:?}");
    };
    assert_eq!(response.data.god, "god_18");
    assert_eq!(response.etag.as_deref(), Some(GOD_RANKS_ETAG));
    assert_eq!(
        only_if_none_match(&server).await.as_deref(),
        Some("\"stale\"")
    );
}

/// Hand-written body, not a recording: fields and enum values the API might
/// add later must not break decoding. It also has what the recording lacks:
/// a band delta, a band without games (zero counts and null rates) and a
/// rank floor this crate does not know.
#[tokio::test]
async fn god_rank_stats_tolerate_unknown_fields_unknown_enum_values_and_nulls() {
    let body = r#"{
        "data": {
            "god": "god_5",
            "bands": [{
                "band": "obsidian-only", "minSr": 3800, "maxSr": 4399,
                "games": 2728, "wins": 1488, "winRate": 0.5455,
                "winRateLowerBound": 0.5267, "winRateUpperBound": 0.5641,
                "aBandFieldFromTheFuture": 1
            }, {
                "band": "deity-only", "minSr": 6000, "maxSr": null,
                "games": 0, "wins": 0, "winRate": null,
                "winRateLowerBound": null, "winRateUpperBound": null
            }],
            "bandDelta": -0.0476,
            "floors": [{
                "rank": {"id": "deity", "minSr": 6000, "label": "Deity and above"},
                "games": 0, "wins": 0, "winRate": null,
                "winRateLowerBound": null, "winRateUpperBound": null,
                "pickRate": null, "aFloorFieldFromTheFuture": []
            }],
            "aDataFieldFromTheFuture": {}
        },
        "meta": {
            "release": "r1-test",
            "computedAt": "2027-01-01T00:00:00Z",
            "sample": {
                "obsidian": {"matches": 1, "games": 2, "wins": 1, "winRate": null, "playersPerMatch": 2},
                "master": {"matches": 0, "games": 0, "wins": 0, "winRate": null, "playersPerMatch": 0},
                "demigod": {"matches": 0, "games": 0, "wins": 0, "winRate": null, "playersPerMatch": 0},
                "deity": {"matches": 0, "games": 0, "wins": 0, "winRate": null, "playersPerMatch": 0}
            },
            "scope": {"role": "jungle", "roleRequested": "main", "window": {"id": "30d"}},
            "requested": {"input": "loki", "id": "god_5", "name": "Loki"},
            "names": {"god_5": "Loki"},
            "aMetaFieldFromTheFuture": true
        }
    }"#;
    let server = server_with(body).await;
    let client = client_for(&server);

    let response = client
        .god_rank_stats("loki", GodRankStatsOptions::default())
        .await
        .expect("unknown fields and values should not break decoding");

    assert_eq!(response.release, "r1-test");
    let ranks = response.data;
    assert_eq!(ranks.god, "god_5");
    assert_eq!(ranks.band_delta, Some(-0.0476));

    assert_eq!(ranks.bands[0].band, RankBand::ObsidianOnly);
    assert_eq!(ranks.bands[0].band.as_str(), "obsidian-only");
    let unknown = &ranks.bands[1];
    assert_eq!(unknown.band, RankBand::Unknown("deity-only".to_owned()));
    assert_eq!(unknown.band.as_str(), "deity-only");
    assert_eq!(unknown.max_sr, None);
    assert_eq!((unknown.games, unknown.wins), (0, 0));
    assert_eq!(unknown.win_rate, None);
    assert_eq!(unknown.win_rate_lower_bound, None);
    assert_eq!(unknown.win_rate_upper_bound, None);

    let floor = &ranks.floors[0];
    assert_eq!((floor.rank.id.as_str(), floor.rank.min_sr), ("deity", 6000));
    assert_eq!(floor.win_rate, None);
    assert_eq!(floor.pick_rate, None);

    assert_eq!(ranks.sample.expect("sample").obsidian.win_rate, None);
    assert_eq!(ranks.names["god_5"], "Loki");
}

/// Hand-written body, not a recording: a `meta` with nothing but the
/// release still decodes, with the extra fields empty.
#[tokio::test]
async fn god_rank_stats_decode_without_the_optional_meta_fields() {
    let body = r#"{
        "data": {"god": "god_5", "bands": [], "bandDelta": null, "floors": []},
        "meta": {"release": "r1-test"}
    }"#;
    let server = server_with(body).await;
    let client = client_for(&server);

    let ranks = client
        .god_rank_stats("god_5", GodRankStatsOptions::default())
        .await
        .expect("a bare meta should decode")
        .data;

    assert!(ranks.bands.is_empty() && ranks.floors.is_empty());
    assert_eq!(ranks.band_delta, None);
    assert_eq!(ranks.computed_at, None);
    assert!(ranks.sample.is_none());
    assert!(ranks.names.is_empty());
}
