//! Rank and patch trends through the public client against a local mock
//! server.
//!
//! The fixtures are real, untrimmed responses recorded from release
//! `r1797556484-e85ff0bde96f4bb4`: `GET /v1/stats/ranks` and
//! `GET /v1/stats/patches?rank=master`. The `ETag` and `Cache-Control`
//! values are the ones the real API sent with them.

use std::time::Duration;

use smitebrain_api::{
    Client, PatchTrendsOptions, PatchTrendsOrder, Rank, RankTrendBandId, RankTrendsOptions,
    RankTrendsOrder, Revalidated, Role, RoleFilter, StatsWindow,
};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const RANK_TRENDS: &str = include_str!("fixtures/stats-ranks.r1797556484-e85ff0bde96f4bb4.json");
const PATCH_TRENDS: &str =
    include_str!("fixtures/stats-patches.rank-master.r1797556484-e85ff0bde96f4bb4.json");
/// The release the fixtures were recorded from.
const RELEASE: &str = "r1797556484-e85ff0bde96f4bb4";
/// The `ETag` headers the real API sent with each fixture, quotes included.
const RANK_TRENDS_ETAG: &str =
    "\"79916fc5b31ae309d9eaff3f35d7dcf99748e742f5ae586fe22187750f218290\"";
const PATCH_TRENDS_ETAG: &str =
    "\"d2d8daae89056e4297eca52121d7001d4eab9b6bc33abe3d6cb96bf5d2c70d4e\"";
/// The `Cache-Control` header the real API sent with both fixtures.
const CACHE_CONTROL: &str = "public, max-age=300";

const RANKS_PATH: &str = "/v1/stats/ranks";
const PATCHES_PATH: &str = "/v1/stats/patches";

fn client_for(server: &MockServer) -> Client {
    Client::builder().base_url(server.uri()).build()
}

async fn server_answering(endpoint: &str, response: ResponseTemplate) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(endpoint))
        .respond_with(response)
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

async fn server_with_rank_trends() -> MockServer {
    server_answering(
        RANKS_PATH,
        ResponseTemplate::new(200)
            .insert_header("ETag", RANK_TRENDS_ETAG)
            .insert_header("Cache-Control", CACHE_CONTROL)
            .set_body_raw(RANK_TRENDS, "application/json"),
    )
    .await
}

#[tokio::test]
async fn rank_trends_list_each_god_with_its_bands_floors_and_band_delta() {
    let server = server_with_rank_trends().await;
    let client = client_for(&server);

    let trends = client
        .rank_trends(RankTrendsOptions::default())
        .await
        .expect("rank trends should load")
        .data;

    assert_eq!(trends.gods.len(), 98);

    let first = &trends.gods[0];
    assert_eq!(first.god, "god_55");
    assert_eq!(first.band_delta, Some(0.0335));

    assert_eq!(first.bands.len(), 3);
    let obsidian_only = &first.bands[0];
    assert_eq!(obsidian_only.band, RankTrendBandId::ObsidianOnly);
    assert_eq!(obsidian_only.min_sr, 3800);
    assert_eq!(obsidian_only.max_sr, Some(4399));
    assert_eq!(obsidian_only.games, 4087);
    assert_eq!(obsidian_only.wins, 1957);
    assert_eq!(obsidian_only.win_rate, Some(0.4788));
    assert_eq!(obsidian_only.win_rate_lower_bound, Some(0.4635));
    assert_eq!(obsidian_only.win_rate_upper_bound, Some(0.4942));
    assert_eq!(first.bands[1].band, RankTrendBandId::MasterOnly);
    assert_eq!(first.bands[1].min_sr, 4400);
    assert_eq!(first.bands[1].max_sr, Some(4999));
    let demigod_plus = &first.bands[2];
    assert_eq!(demigod_plus.band, RankTrendBandId::DemigodPlus);
    assert_eq!(demigod_plus.min_sr, 5000);
    assert_eq!(demigod_plus.max_sr, None);
    assert_eq!(demigod_plus.games, 1495);
    assert_eq!(demigod_plus.win_rate, Some(0.5124));

    assert_eq!(first.floors.len(), 3);
    let obsidian = &first.floors[0];
    assert_eq!(obsidian.rank.id, "obsidian");
    assert_eq!(obsidian.rank.min_sr, 3800);
    assert_eq!(obsidian.games, 7681);
    assert_eq!(obsidian.wins, 3752);
    assert_eq!(obsidian.win_rate, Some(0.4885));
    assert_eq!(obsidian.win_rate_lower_bound, Some(0.4773));
    assert_eq!(obsidian.win_rate_upper_bound, Some(0.4997));
    assert_eq!(obsidian.pick_rate, Some(0.1321));
    assert_eq!(first.floors[1].rank.id, "master");
    assert_eq!(first.floors[1].rank.min_sr, 4400);
    assert_eq!(first.floors[2].rank.id, "demigod");
    assert_eq!(first.floors[2].games, 1495);
    assert_eq!(first.floors[2].pick_rate, Some(0.0919));

    let last = &trends.gods[97];
    assert_eq!(last.god, "god_98");
    assert_eq!(last.band_delta, Some(0.0334));
    assert_eq!(last.bands[0].games, 159);
    assert_eq!(last.bands[0].win_rate, Some(0.2453));
    assert_eq!(last.floors[0].games, 371);
    assert_eq!(last.floors[0].wins, 102);
}

#[tokio::test]
async fn rank_trends_describe_their_scope_and_the_cohort_at_each_floor() {
    let server = server_with_rank_trends().await;
    let client = client_for(&server);

    let trends = client
        .rank_trends(RankTrendsOptions::default())
        .await
        .expect("rank trends should load")
        .data;

    assert_eq!(trends.computed_at.as_deref(), Some("2026-12-18T01:14:44Z"));

    let scope = trends.scope.expect("scope");
    assert_eq!(scope.role, None);
    assert_eq!(scope.min_games, 50);
    assert_eq!(scope.window.id, StatsWindow::Days30);
    assert_eq!(scope.window.patch, None);
    assert_eq!(scope.window.starts_at, "2026-11-18T01:14:44Z");
    assert_eq!(scope.window.ends_at, "2026-12-18T01:14:44Z");
    assert_eq!(scope.window.patches, ["ob48", "ob49", "ob50"]);

    let samples = trends.samples.expect("samples");
    assert_eq!(samples.obsidian.matches, 57878);
    assert_eq!(samples.obsidian.games, 321868);
    assert_eq!(samples.obsidian.wins, 167763);
    assert_eq!(samples.obsidian.win_rate, Some(0.5212));
    assert_eq!(samples.obsidian.players_per_match, 5.534);
    assert_eq!(samples.master.matches, 29336);
    assert_eq!(samples.master.games, 150131);
    assert_eq!(samples.demigod.games, 64886);
    assert_eq!(samples.demigod.players_per_match, 3.99);

    let count = trends.count.expect("count");
    assert_eq!(count.matched, 98);
    assert_eq!(count.returned, 98);

    assert_eq!(trends.names.len(), 98);
    assert_eq!(trends.names["god_55"], "Janus");
    assert_eq!(trends.names["god_98"], "Maman Brigitte");
}

#[tokio::test]
async fn rank_trends_response_carries_release_etag_and_cache_lifetime() {
    let server = server_with_rank_trends().await;
    let client = client_for(&server);

    let response = client
        .rank_trends(RankTrendsOptions::default())
        .await
        .expect("rank trends should load");

    assert_eq!(response.release, RELEASE);
    assert_eq!(response.etag.as_deref(), Some(RANK_TRENDS_ETAG));
    assert_eq!(response.cache_lifetime, Some(Duration::from_secs(300)));
}

#[tokio::test]
async fn rank_trends_with_default_options_send_no_query() {
    let server = server_with_rank_trends().await;
    let client = client_for(&server);

    client
        .rank_trends(RankTrendsOptions::default())
        .await
        .expect("rank trends should load");

    let (path, query) = only_request(&server).await;
    assert_eq!(path, RANKS_PATH);
    assert_eq!(query, None);
}

#[tokio::test]
async fn every_rank_trends_option_is_sent_with_the_value_the_api_documents() {
    let server = server_with_rank_trends().await;
    let client = client_for(&server);
    let options = RankTrendsOptions::new()
        .role(Role::Mid)
        .window(StatsWindow::Days14)
        .min_games(100)
        .limit(10)
        .order(RankTrendsOrder::Rise)
        .release(RELEASE);

    client
        .rank_trends(options)
        .await
        .expect("rank trends should load");

    let (path, query) = only_request(&server).await;
    assert_eq!(path, RANKS_PATH);
    assert_eq!(
        query.as_deref(),
        Some(
            "role=mid&window=14d&minGames=100&limit=10&order=rise\
             &release=r1797556484-e85ff0bde96f4bb4"
        )
    );
}

#[tokio::test]
async fn each_rank_trends_order_and_window_is_sent_as_the_value_the_api_documents() {
    let server = server_with_rank_trends().await;
    let client = client_for(&server);
    let requests_to_make = [
        (
            RankTrendsOptions::new().order(RankTrendsOrder::Games),
            "order=games",
        ),
        (
            RankTrendsOptions::new().order(RankTrendsOrder::Rise),
            "order=rise",
        ),
        (
            RankTrendsOptions::new().order(RankTrendsOrder::Fall),
            "order=fall",
        ),
        (
            RankTrendsOptions::new().window(StatsWindow::CurrentPatch),
            "window=current-patch",
        ),
        (
            RankTrendsOptions::new().window(StatsWindow::PreviousPatch),
            "window=previous-patch",
        ),
        (
            RankTrendsOptions::new().window(StatsWindow::Days7),
            "window=7d",
        ),
        (
            RankTrendsOptions::new().window(StatsWindow::Days30),
            "window=30d",
        ),
        (
            RankTrendsOptions::new().window(StatsWindow::Patch("ob49".to_owned())),
            "window=ob49",
        ),
    ];

    for (options, _) in &requests_to_make {
        client
            .rank_trends(options.clone())
            .await
            .expect("rank trends should load");
    }

    let requests = server.received_requests().await.expect("recording is on");
    let queries: Vec<Option<&str>> = requests.iter().map(|request| request.url.query()).collect();
    let expected: Vec<Option<&str>> = requests_to_make
        .iter()
        .map(|(_, query)| Some(*query))
        .collect();
    assert_eq!(queries, expected);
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

/// The `If-None-Match` header of the only request the server received.
async fn only_if_none_match(server: &MockServer) -> Option<String> {
    let requests = server.received_requests().await.expect("recording is on");
    assert_eq!(requests.len(), 1);
    requests[0]
        .headers
        .get("If-None-Match")
        .map(|value| value.to_str().expect("a text header").to_owned())
}

#[tokio::test]
async fn rank_trends_send_a_prior_etag_and_report_not_modified() {
    let server = revalidating_server(RANKS_PATH, RANK_TRENDS_ETAG, RANK_TRENDS).await;
    let client = client_for(&server);

    let outcome = client
        .rank_trends(RankTrendsOptions::new().order(RankTrendsOrder::Fall))
        .if_none_match(RANK_TRENDS_ETAG)
        .await
        .expect("a 304 is not an error");

    let Revalidated::NotModified(not_modified) = outcome else {
        panic!("expected not modified, got {outcome:?}");
    };
    assert_eq!(not_modified.etag.as_deref(), Some(RANK_TRENDS_ETAG));
    assert_eq!(not_modified.cache_lifetime, Some(Duration::from_secs(300)));
    assert_eq!(
        only_if_none_match(&server).await.as_deref(),
        Some(RANK_TRENDS_ETAG)
    );
    let (path, query) = only_request(&server).await;
    assert_eq!(path, RANKS_PATH);
    assert_eq!(query.as_deref(), Some("order=fall"));
}

/// Hand-written body, not a recording: fields and enum values the API might
/// add later must not break decoding, a god below the minimum has no band
/// delta, and rates are null without games.
#[tokio::test]
async fn rank_trends_tolerate_unknown_fields_unknown_enum_values_and_nulls() {
    let body = r#"{
        "data": [{
            "god": "god_1000",
            "bands": [{
                "band": "deity-only", "minSr": 5600, "maxSr": null,
                "games": 0, "wins": 0, "winRate": null,
                "winRateLowerBound": null, "winRateUpperBound": null,
                "aBandFieldFromTheFuture": 1
            }],
            "bandDelta": null,
            "floors": [{
                "rank": {"id": "deity", "minSr": 5600, "label": "Deity"},
                "games": 0, "wins": 0, "winRate": null,
                "winRateLowerBound": null, "winRateUpperBound": null,
                "pickRate": null, "aFloorFieldFromTheFuture": true
            }],
            "tier": "S"
        }],
        "meta": {
            "release": "r1797556484-e85ff0bde96f4bb4",
            "computedAt": "2026-12-18T01:14:44Z",
            "scope": {
                "role": "roamer",
                "roleRequested": "main",
                "window": {
                    "id": "ob51", "patch": "ob51",
                    "startsAt": "2026-12-29T11:30:00Z", "endsAt": "2026-12-30T01:14:44Z",
                    "patches": ["ob51"], "aWindowFieldFromTheFuture": 1
                },
                "minGames": 0,
                "aScopeFieldFromTheFuture": 1
            },
            "sample": {
                "obsidian": {
                    "matches": 0, "games": 0, "wins": 0, "winRate": null,
                    "playersPerMatch": 0
                },
                "master": {
                    "matches": 0, "games": 0, "wins": 0, "winRate": null,
                    "playersPerMatch": 0
                },
                "demigod": {
                    "matches": 0, "games": 0, "wins": 0, "winRate": null,
                    "playersPerMatch": 0
                },
                "deity": {
                    "matches": 0, "games": 0, "wins": 0, "winRate": null,
                    "playersPerMatch": 0
                }
            },
            "count": {"matched": 1, "returned": 1},
            "names": {"god_1000": "Future"},
            "notes": [{"code": "small_sample", "message": "Few games."}],
            "aMetaFieldFromTheFuture": [1, 2, 3]
        },
        "aNewTopLevelField": "ignored"
    }"#;
    let server = server_answering(
        RANKS_PATH,
        ResponseTemplate::new(200).set_body_raw(body, "application/json"),
    )
    .await;
    let client = client_for(&server);

    let response = client
        .rank_trends(RankTrendsOptions::default())
        .await
        .expect("rank trends should load");

    assert_eq!(response.release, RELEASE);
    let trends = response.data;
    let god = &trends.gods[0];
    assert_eq!(god.god, "god_1000");
    assert_eq!(god.band_delta, None);
    let band = &god.bands[0];
    assert_eq!(band.band, RankTrendBandId::Unknown("deity-only".to_owned()));
    assert_eq!(band.max_sr, None);
    assert_eq!(band.win_rate, None);
    assert_eq!(band.win_rate_lower_bound, None);
    assert_eq!(band.win_rate_upper_bound, None);
    let floor = &god.floors[0];
    assert_eq!(floor.rank.id, "deity");
    assert_eq!(floor.rank.min_sr, 5600);
    assert_eq!(floor.win_rate, None);
    assert_eq!(floor.pick_rate, None);

    let scope = trends.scope.expect("scope");
    assert_eq!(scope.role, Some(Role::Unknown("roamer".to_owned())));
    assert_eq!(scope.min_games, 0);
    assert_eq!(scope.window.id, StatsWindow::Patch("ob51".to_owned()));
    assert_eq!(scope.window.patch.as_deref(), Some("ob51"));
    assert_eq!(trends.samples.expect("samples").obsidian.win_rate, None);
    assert_eq!(trends.names["god_1000"], "Future");
}

async fn server_with_patch_trends() -> MockServer {
    server_answering(
        PATCHES_PATH,
        ResponseTemplate::new(200)
            .insert_header("ETag", PATCH_TRENDS_ETAG)
            .insert_header("Cache-Control", CACHE_CONTROL)
            .set_body_raw(PATCH_TRENDS, "application/json"),
    )
    .await
}

#[tokio::test]
async fn patch_trends_list_each_god_on_both_patches_with_the_change_between_them() {
    let server = server_with_patch_trends().await;
    let client = client_for(&server);

    let trends = client
        .patch_trends(Rank::Master, PatchTrendsOptions::default())
        .await
        .expect("patch trends should load")
        .data;

    assert_eq!(trends.gods.len(), 66);

    let first = &trends.gods[0];
    assert_eq!(first.god, "god_35");
    assert_eq!(first.win_rate_delta, Some(0.0688));
    assert_eq!(first.pick_rate_delta, Some(0.0044));
    assert_eq!(first.previous.patch, "ob49");
    assert_eq!(first.previous.games, 1068);
    assert_eq!(first.previous.wins, 512);
    assert_eq!(first.previous.win_rate, Some(0.4794));
    assert_eq!(first.previous.win_rate_lower_bound, Some(0.4496));
    assert_eq!(first.previous.win_rate_upper_bound, Some(0.5094));
    assert_eq!(first.previous.pick_rate, Some(0.0809));
    assert_eq!(first.current.patch, "ob50");
    assert_eq!(first.current.games, 197);
    assert_eq!(first.current.wins, 108);
    assert_eq!(first.current.win_rate, Some(0.5482));
    assert_eq!(first.current.win_rate_lower_bound, Some(0.4785));
    assert_eq!(first.current.win_rate_upper_bound, Some(0.6161));
    assert_eq!(first.current.pick_rate, Some(0.0853));

    let last = &trends.gods[65];
    assert_eq!(last.god, "god_38");
    assert_eq!(last.win_rate_delta, Some(-0.0859));
    assert_eq!(last.pick_rate_delta, Some(0.0155));
    assert_eq!(last.previous.games, 402);
    assert_eq!(last.current.games, 106);
    assert_eq!(last.current.win_rate, Some(0.434));
}

#[tokio::test]
async fn patch_trends_describe_their_scope_and_the_cohort_on_each_patch() {
    let server = server_with_patch_trends().await;
    let client = client_for(&server);

    let trends = client
        .patch_trends(Rank::Master, PatchTrendsOptions::default())
        .await
        .expect("patch trends should load")
        .data;

    assert_eq!(trends.computed_at.as_deref(), Some("2026-12-18T01:14:44Z"));

    let scope = trends.scope.expect("scope");
    assert_eq!(scope.rank.id, "master");
    assert_eq!(scope.rank.min_sr, 4400);
    assert_eq!(scope.role, None);
    assert_eq!(scope.window.id, StatsWindow::CurrentPatch);
    assert_eq!(scope.window.patch.as_deref(), Some("ob50"));
    assert_eq!(scope.window.starts_at, "2026-12-15T11:30:00Z");
    assert_eq!(scope.window.ends_at, "2026-12-18T01:14:44Z");
    assert_eq!(scope.window.patches, ["ob50"]);
    let previous_window = scope.previous_window.expect("previous window");
    assert_eq!(previous_window.id, StatsWindow::PreviousPatch);
    assert_eq!(previous_window.patch.as_deref(), Some("ob49"));
    assert_eq!(previous_window.starts_at, "2026-12-01T11:30:00Z");
    assert_eq!(previous_window.ends_at, "2026-12-15T11:30:00Z");
    assert_eq!(previous_window.patches, ["ob49"]);

    let sample = trends.sample.expect("sample");
    assert_eq!(sample.matches, 2318);
    assert_eq!(sample.games, 13744);
    assert_eq!(sample.wins, 7147);
    assert_eq!(sample.win_rate, Some(0.52));
    assert_eq!(sample.players_per_match, 5.954);
    let previous_sample = trends.previous_sample.expect("previous sample");
    assert_eq!(previous_sample.matches, 13199);
    assert_eq!(previous_sample.games, 66891);
    assert_eq!(previous_sample.wins, 35014);
    assert_eq!(previous_sample.win_rate, Some(0.5234));
    assert_eq!(previous_sample.players_per_match, 5.069);

    let count = trends.count.expect("count");
    assert_eq!(count.matched, 66);
    assert_eq!(count.returned, 66);

    assert_eq!(trends.names.len(), 66);
    assert_eq!(trends.names["god_35"], "Cu Chulainn");
    assert_eq!(trends.names["god_38"], "Danzaburou");
}

#[tokio::test]
async fn patch_trends_response_carries_release_etag_and_cache_lifetime() {
    let server = server_with_patch_trends().await;
    let client = client_for(&server);

    let response = client
        .patch_trends(Rank::Master, PatchTrendsOptions::default())
        .await
        .expect("patch trends should load");

    assert_eq!(response.release, RELEASE);
    assert_eq!(response.etag.as_deref(), Some(PATCH_TRENDS_ETAG));
    assert_eq!(response.cache_lifetime, Some(Duration::from_secs(300)));
}

#[tokio::test]
async fn patch_trends_with_default_options_send_only_the_required_rank() {
    let server = server_with_patch_trends().await;
    let client = client_for(&server);

    client
        .patch_trends(Rank::Master, PatchTrendsOptions::default())
        .await
        .expect("patch trends should load");

    let (path, query) = only_request(&server).await;
    assert_eq!(path, PATCHES_PATH);
    assert_eq!(query.as_deref(), Some("rank=master"));
}

#[tokio::test]
async fn every_patch_trends_option_is_sent_with_the_value_the_api_documents() {
    let server = server_with_patch_trends().await;
    let client = client_for(&server);
    let options = PatchTrendsOptions::new()
        .role(RoleFilter::Main)
        .god("Sun Wukong")
        .min_games(250)
        .limit(10)
        .order(PatchTrendsOrder::Fall)
        .release(RELEASE);

    client
        .patch_trends(Rank::Demigod, options)
        .await
        .expect("patch trends should load");

    let (path, query) = only_request(&server).await;
    assert_eq!(path, PATCHES_PATH);
    assert_eq!(
        query.as_deref(),
        Some(
            "rank=demigod&role=main&god=Sun+Wukong&minGames=250&limit=10&order=fall\
             &release=r1797556484-e85ff0bde96f4bb4"
        )
    );
}

#[tokio::test]
async fn each_patch_trends_rank_role_and_order_is_sent_as_the_value_the_api_documents() {
    let server = server_with_patch_trends().await;
    let client = client_for(&server);
    let requests_to_make = [
        (
            Rank::Obsidian,
            PatchTrendsOptions::new().order(PatchTrendsOrder::Rise),
            "rank=obsidian&order=rise",
        ),
        (
            Rank::Master,
            PatchTrendsOptions::new().order(PatchTrendsOrder::Fall),
            "rank=master&order=fall",
        ),
        (
            Rank::Demigod,
            PatchTrendsOptions::new().order(PatchTrendsOrder::MostPlayed),
            "rank=demigod&order=most-played",
        ),
        (
            Rank::Master,
            PatchTrendsOptions::new().role(Role::Jungle),
            "rank=master&role=jungle",
        ),
        (
            Rank::Master,
            PatchTrendsOptions::new().role(RoleFilter::Only(Role::Support)),
            "rank=master&role=support",
        ),
    ];

    for (rank, options, _) in &requests_to_make {
        client
            .patch_trends(*rank, options.clone())
            .await
            .expect("patch trends should load");
    }

    let requests = server.received_requests().await.expect("recording is on");
    let queries: Vec<Option<&str>> = requests.iter().map(|request| request.url.query()).collect();
    let expected: Vec<Option<&str>> = requests_to_make
        .iter()
        .map(|(_, _, query)| Some(*query))
        .collect();
    assert_eq!(queries, expected);
}

#[tokio::test]
async fn patch_trends_send_a_prior_etag_and_report_not_modified() {
    let server = revalidating_server(PATCHES_PATH, PATCH_TRENDS_ETAG, PATCH_TRENDS).await;
    let client = client_for(&server);

    let outcome = client
        .patch_trends(Rank::Master, PatchTrendsOptions::default())
        .if_none_match(PATCH_TRENDS_ETAG)
        .await
        .expect("a 304 is not an error");

    let Revalidated::NotModified(not_modified) = outcome else {
        panic!("expected not modified, got {outcome:?}");
    };
    assert_eq!(not_modified.etag.as_deref(), Some(PATCH_TRENDS_ETAG));
    assert_eq!(not_modified.cache_lifetime, Some(Duration::from_secs(300)));
    assert_eq!(
        only_if_none_match(&server).await.as_deref(),
        Some(PATCH_TRENDS_ETAG)
    );
    let (path, query) = only_request(&server).await;
    assert_eq!(path, PATCHES_PATH);
    assert_eq!(query.as_deref(), Some("rank=master"));
}

/// Hand-written body, not a recording: fields and enum values the API might
/// add later must not break decoding, and a god without games on one patch
/// has null rates and null deltas.
#[tokio::test]
async fn patch_trends_tolerate_unknown_fields_unknown_enum_values_and_nulls() {
    let body = r#"{
        "data": [{
            "god": "god_1000",
            "previous": {
                "patch": "ob50", "games": 0, "wins": 0, "winRate": null,
                "winRateLowerBound": null, "winRateUpperBound": null, "pickRate": null,
                "aRecordFieldFromTheFuture": 1
            },
            "current": {
                "patch": "ob51", "games": 12, "wins": 6, "winRate": 0.5,
                "winRateLowerBound": 0.2538, "winRateUpperBound": 0.7462, "pickRate": 0.01
            },
            "winRateDelta": null,
            "pickRateDelta": null,
            "banRateDelta": 0.1
        }],
        "meta": {
            "release": "r1797556484-e85ff0bde96f4bb4",
            "computedAt": "2026-12-30T01:14:44Z",
            "scope": {
                "rank": {"id": "deity", "minSr": 5600, "label": "Deity"},
                "role": "roamer",
                "roleRequested": "main",
                "window": {
                    "id": "current-patch", "patch": "ob51",
                    "startsAt": "2026-12-29T11:30:00Z", "endsAt": "2026-12-30T01:14:44Z",
                    "patches": ["ob51"], "aWindowFieldFromTheFuture": 1
                },
                "previousWindow": {
                    "id": "previous-patch", "patch": "ob50",
                    "startsAt": "2026-12-15T11:30:00Z", "endsAt": "2026-12-29T11:30:00Z",
                    "patches": ["ob50"]
                },
                "aScopeFieldFromTheFuture": 1
            },
            "sample": {
                "matches": 20, "games": 100, "wins": 52, "winRate": 0.52,
                "playersPerMatch": 5, "aSampleFieldFromTheFuture": true
            },
            "previousSample": {
                "matches": 0, "games": 0, "wins": 0, "winRate": null,
                "playersPerMatch": 0
            },
            "count": {"matched": 1, "returned": 1},
            "names": {"god_1000": "Future"},
            "notes": [{"code": "small_sample", "message": "Few games."}],
            "aMetaFieldFromTheFuture": [1, 2, 3]
        },
        "aNewTopLevelField": "ignored"
    }"#;
    let server = server_answering(
        PATCHES_PATH,
        ResponseTemplate::new(200).set_body_raw(body, "application/json"),
    )
    .await;
    let client = client_for(&server);

    let response = client
        .patch_trends(Rank::Master, PatchTrendsOptions::new().god("god_1000"))
        .await
        .expect("patch trends should load");

    assert_eq!(response.release, RELEASE);
    let trends = response.data;
    let god = &trends.gods[0];
    assert_eq!(god.god, "god_1000");
    assert_eq!(god.win_rate_delta, None);
    assert_eq!(god.pick_rate_delta, None);
    assert_eq!(god.previous.games, 0);
    assert_eq!(god.previous.win_rate, None);
    assert_eq!(god.previous.win_rate_lower_bound, None);
    assert_eq!(god.previous.win_rate_upper_bound, None);
    assert_eq!(god.previous.pick_rate, None);
    assert_eq!(god.current.win_rate, Some(0.5));

    let scope = trends.scope.expect("scope");
    assert_eq!(scope.rank.id, "deity");
    assert_eq!(scope.role, Some(Role::Unknown("roamer".to_owned())));
    assert_eq!(scope.window.patch.as_deref(), Some("ob51"));
    assert_eq!(
        trends.previous_sample.expect("previous sample").win_rate,
        None
    );
    assert_eq!(trends.names["god_1000"], "Future");
}

/// Hand-written body, not a recording: the API documents that when the
/// previous patch has no stats, the result is empty and the previous window
/// and sample are null.
#[tokio::test]
async fn patch_trends_without_a_previous_patch_are_empty_with_no_previous_window() {
    let body = r#"{
        "data": [],
        "meta": {
            "release": "r1797556484-e85ff0bde96f4bb4",
            "computedAt": "2026-12-18T01:14:44Z",
            "scope": {
                "rank": {"id": "master", "minSr": 4400},
                "role": null,
                "window": {
                    "id": "current-patch", "patch": "ob50",
                    "startsAt": "2026-12-15T11:30:00Z", "endsAt": "2026-12-18T01:14:44Z",
                    "patches": ["ob50"]
                },
                "previousWindow": null
            },
            "sample": {
                "matches": 2318, "games": 13744, "wins": 7147, "winRate": 0.52,
                "playersPerMatch": 5.954
            },
            "previousSample": null,
            "count": {"matched": 0, "returned": 0},
            "names": {}
        }
    }"#;
    let server = server_answering(
        PATCHES_PATH,
        ResponseTemplate::new(200).set_body_raw(body, "application/json"),
    )
    .await;
    let client = client_for(&server);

    let trends = client
        .patch_trends(Rank::Master, PatchTrendsOptions::default())
        .await
        .expect("patch trends should load")
        .data;

    assert!(trends.gods.is_empty());
    assert_eq!(trends.scope.expect("scope").previous_window, None);
    assert_eq!(trends.previous_sample, None);
    assert_eq!(trends.sample.expect("sample").games, 13744);
    assert_eq!(trends.count.expect("count").matched, 0);
    assert!(trends.names.is_empty());
}
