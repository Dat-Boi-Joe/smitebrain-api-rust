//! God tier-list stats through the public client against a local mock server.
//!
//! The fixture is a real, untrimmed `GET /v1/stats/gods?rank=master` response
//! recorded from release `r1797556484-e85ff0bde96f4bb4`. The `ETag` and
//! `Cache-Control` values are the ones the real API sent with it.
//!
//! `release-expired` is the real `410` body the API sent for a request pinned
//! to a release older than that one.

use std::time::Duration;

use smitebrain_api::{Client, Error, GodStatsOptions, GodStatsSort, Rank, Role, StatsWindow};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const GOD_STATS: &str =
    include_str!("fixtures/stats-gods.rank-master.r1797556484-e85ff0bde96f4bb4.json");
const RELEASE_EXPIRED: &str =
    include_str!("fixtures/release-expired.r1797556484-e85ff0bde96f4bb4.json");
/// The release the fixture was recorded from.
const RELEASE: &str = "r1797556484-e85ff0bde96f4bb4";
/// The `ETag` header the real API sent with the fixture, quotes included.
const ETAG: &str = "\"9f2953fd0ab16c74cc5bd3605ec0b97f97d784c56de7032a30e03b8d6ef93453\"";
/// The `Cache-Control` header the real API sent with the fixture.
const CACHE_CONTROL: &str = "public, max-age=300";

fn client_for(server: &MockServer) -> Client {
    Client::builder().base_url(server.uri()).build()
}

async fn server_answering(response: ResponseTemplate) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/stats/gods"))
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

async fn server_with_god_stats() -> MockServer {
    server_answering(
        ResponseTemplate::new(200)
            .insert_header("ETag", ETAG)
            .insert_header("Cache-Control", CACHE_CONTROL)
            .set_body_raw(GOD_STATS, "application/json"),
    )
    .await
}

#[tokio::test]
async fn god_stats_lists_each_god_with_its_record_rates_roles_and_averages() {
    let server = server_with_god_stats().await;
    let client = client_for(&server);

    let stats = client
        .god_stats(Rank::Master, GodStatsOptions::default())
        .await
        .expect("god stats should load")
        .data;

    assert_eq!(stats.gods.len(), 98);

    let first = &stats.gods[0];
    assert_eq!(first.god, "god_45");
    assert_eq!(first.games, 463);
    assert_eq!(first.wins, 237);
    assert_eq!(first.win_rate, Some(0.5119));
    assert_eq!(first.win_rate_lower_bound, Some(0.4664));
    assert_eq!(first.win_rate_upper_bound, Some(0.5571));
    assert_eq!(first.pick_rate, Some(0.2006));

    assert_eq!(first.roles.len(), 5);
    let carry = &first.roles[0];
    assert_eq!(carry.role, Role::Carry);
    assert_eq!(carry.games, 327);
    assert_eq!(carry.wins, 163);
    assert_eq!(carry.win_rate, Some(0.4985));
    assert_eq!(carry.win_rate_lower_bound, Some(0.4446));
    assert_eq!(carry.win_rate_upper_bound, Some(0.5524));
    assert_eq!(carry.share, Some(0.7063));
    assert_eq!(first.roles[4].role, Role::Support);
    assert_eq!(first.roles[4].games, 3);

    assert_eq!(first.averages.kills, Some(7.9));
    assert_eq!(first.averages.deaths, Some(6.0));
    assert_eq!(first.averages.assists, Some(7.2));
    assert_eq!(first.averages.damage, Some(33031.0));
    assert_eq!(first.averages.damage_mitigated, Some(14739.6));
    assert_eq!(first.averages.damage_taken, Some(29158.4));

    let last = &stats.gods[97];
    assert_eq!(last.god, "god_50");
    assert_eq!(last.games, 5);
    assert_eq!(last.wins, 2);
    assert_eq!(last.win_rate, Some(0.4));
    assert_eq!(last.pick_rate, Some(0.0022));
    assert_eq!(last.roles.len(), 1);
    assert_eq!(last.roles[0].share, Some(1.0));
}

#[tokio::test]
async fn god_stats_describe_the_cohort_they_were_drawn_from() {
    let server = server_with_god_stats().await;
    let client = client_for(&server);

    let stats = client
        .god_stats(Rank::Master, GodStatsOptions::default())
        .await
        .expect("god stats should load")
        .data;

    assert_eq!(stats.computed_at.as_deref(), Some("2026-12-18T01:14:44Z"));

    let sample = stats.sample.expect("sample");
    assert_eq!(sample.matches, 2318);
    assert_eq!(sample.games, 13744);
    assert_eq!(sample.wins, 7147);
    assert_eq!(sample.win_rate, Some(0.52));
    assert_eq!(sample.players_per_match, 5.954);

    let count = stats.count.expect("count");
    assert_eq!(count.matched, 98);
    assert_eq!(count.returned, 98);

    assert_eq!(stats.names.len(), 98);
    assert_eq!(stats.names["god_45"], "Hachiman");
    assert_eq!(stats.names["god_50"], "Hou Yi");
}

#[tokio::test]
async fn god_stats_response_carries_release_etag_and_cache_lifetime() {
    let server = server_with_god_stats().await;
    let client = client_for(&server);

    let response = client
        .god_stats(Rank::Master, GodStatsOptions::default())
        .await
        .expect("god stats should load");

    assert_eq!(response.release, RELEASE);
    assert_eq!(response.etag.as_deref(), Some(ETAG));
    assert_eq!(response.cache_lifetime, Some(Duration::from_secs(300)));
}

#[tokio::test]
async fn default_options_send_only_the_required_rank() {
    let server = server_with_god_stats().await;
    let client = client_for(&server);

    client
        .god_stats(Rank::Master, GodStatsOptions::default())
        .await
        .expect("god stats should load");

    let (path, query) = only_request(&server).await;
    assert_eq!(path, "/v1/stats/gods");
    assert_eq!(query.as_deref(), Some("rank=master"));
}

#[tokio::test]
async fn every_option_is_sent_with_the_value_the_api_documents() {
    let server = server_with_god_stats().await;
    let client = client_for(&server);
    let options = GodStatsOptions::new()
        .role(Role::Jungle)
        .window(StatsWindow::Days30)
        .sort(GodStatsSort::WinRateLowerBound)
        .min_games(50)
        .limit(10);

    client
        .god_stats(Rank::Demigod, options)
        .await
        .expect("god stats should load");

    let (path, query) = only_request(&server).await;
    assert_eq!(path, "/v1/stats/gods");
    assert_eq!(
        query.as_deref(),
        Some("rank=demigod&role=jungle&window=30d&sort=winRateLowerBound&minGames=50&limit=10")
    );
}

#[tokio::test]
async fn each_window_is_sent_as_the_value_the_api_documents() {
    let server = server_with_god_stats().await;
    let client = client_for(&server);
    let windows = [
        (
            StatsWindow::CurrentPatch,
            "rank=master&window=current-patch",
        ),
        (
            StatsWindow::PreviousPatch,
            "rank=master&window=previous-patch",
        ),
        (StatsWindow::Days7, "rank=master&window=7d"),
        (StatsWindow::Days14, "rank=master&window=14d"),
        (StatsWindow::Days30, "rank=master&window=30d"),
        (
            StatsWindow::Patch("ob49".to_owned()),
            "rank=master&window=ob49",
        ),
    ];

    for (window, _) in &windows {
        client
            .god_stats(Rank::Master, GodStatsOptions::new().window(window.clone()))
            .await
            .expect("god stats should load");
    }

    let requests = server.received_requests().await.expect("recording is on");
    let queries: Vec<Option<&str>> = requests.iter().map(|request| request.url.query()).collect();
    let expected: Vec<Option<&str>> = windows.iter().map(|(_, query)| Some(*query)).collect();
    assert_eq!(queries, expected);
}

#[tokio::test]
async fn each_rank_role_and_sort_is_sent_as_the_value_the_api_documents() {
    let server = server_with_god_stats().await;
    let client = client_for(&server);
    let requests_to_make = [
        (
            Rank::Obsidian,
            GodStatsOptions::new().role(Role::Solo),
            "rank=obsidian&role=solo",
        ),
        (
            Rank::Master,
            GodStatsOptions::new().role(Role::Mid),
            "rank=master&role=mid",
        ),
        (
            Rank::Demigod,
            GodStatsOptions::new().role(Role::Carry),
            "rank=demigod&role=carry",
        ),
        (
            Rank::Master,
            GodStatsOptions::new().role(Role::Support),
            "rank=master&role=support",
        ),
        (
            Rank::Master,
            GodStatsOptions::new().sort(GodStatsSort::Games),
            "rank=master&sort=games",
        ),
        (
            Rank::Master,
            GodStatsOptions::new().sort(GodStatsSort::WinRate),
            "rank=master&sort=winRate",
        ),
        (
            Rank::Master,
            GodStatsOptions::new().sort(GodStatsSort::PickRate),
            "rank=master&sort=pickRate",
        ),
    ];

    for (rank, options, _) in &requests_to_make {
        client
            .god_stats(*rank, options.clone())
            .await
            .expect("god stats should load");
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
async fn a_pinned_release_is_sent_as_the_release_parameter() {
    let server = server_with_god_stats().await;
    let client = client_for(&server);

    client
        .god_stats(Rank::Master, GodStatsOptions::new().release(RELEASE))
        .await
        .expect("god stats should load");

    let (path, query) = only_request(&server).await;
    assert_eq!(path, "/v1/stats/gods");
    assert_eq!(
        query.as_deref(),
        Some("rank=master&release=r1797556484-e85ff0bde96f4bb4")
    );
}

#[tokio::test]
async fn a_pin_to_an_expired_release_is_an_error_with_status_410() {
    let server = server_answering(
        ResponseTemplate::new(410)
            .insert_header("Cache-Control", "no-store")
            .set_body_raw(RELEASE_EXPIRED, "application/problem+json; charset=utf-8"),
    )
    .await;
    let client = client_for(&server);
    let options = GodStatsOptions::new().release("r1700000000-0000000000000000");

    let error = client
        .god_stats(Rank::Master, options)
        .await
        .expect_err("an expired release should fail");

    assert!(
        matches!(&error, Error::Api(api) if api.status == 410),
        "{error:?}"
    );
    let (_, query) = only_request(&server).await;
    assert_eq!(
        query.as_deref(),
        Some("rank=master&release=r1700000000-0000000000000000")
    );
}

/// Hand-written body, not a recording: fields and enum values the API might
/// add later must not break decoding, and rates are null without games.
#[tokio::test]
async fn unknown_fields_unknown_roles_and_null_rates_are_tolerated() {
    let body = r#"{
        "data": [{
            "god": "god_1000", "games": 0, "wins": 0,
            "winRate": null, "winRateLowerBound": null, "winRateUpperBound": null,
            "pickRate": null,
            "roles": [{
                "role": "roamer", "games": 0, "wins": 0, "winRate": null,
                "winRateLowerBound": null, "winRateUpperBound": null, "share": null,
                "aRoleFieldFromTheFuture": 1
            }],
            "averages": {
                "kills": null, "deaths": null, "assists": null, "damage": null,
                "damageMitigated": null, "damageTaken": null, "healing": 12.5
            },
            "tier": "S"
        }],
        "meta": {
            "release": "r1797556484-e85ff0bde96f4bb4",
            "computedAt": "2026-12-18T01:14:44Z",
            "sample": {
                "matches": 0, "games": 0, "wins": 0, "winRate": null,
                "playersPerMatch": 0, "aSampleFieldFromTheFuture": true
            },
            "count": {"matched": 1, "returned": 1},
            "names": {"god_1000": "Future"},
            "aMetaFieldFromTheFuture": [1, 2, 3]
        },
        "aNewTopLevelField": "ignored"
    }"#;
    let server =
        server_answering(ResponseTemplate::new(200).set_body_raw(body, "application/json")).await;
    let client = client_for(&server);

    let response = client
        .god_stats(Rank::Master, GodStatsOptions::default())
        .await
        .expect("god stats should load");

    assert_eq!(response.release, RELEASE);
    let god = &response.data.gods[0];
    assert_eq!(god.god, "god_1000");
    assert_eq!(god.win_rate, None);
    assert_eq!(god.win_rate_lower_bound, None);
    assert_eq!(god.win_rate_upper_bound, None);
    assert_eq!(god.pick_rate, None);
    assert_eq!(god.roles[0].role, Role::Unknown("roamer".to_owned()));
    assert_eq!(god.roles[0].share, None);
    assert_eq!(god.averages.kills, None);
    assert_eq!(god.averages.damage_taken, None);
    assert_eq!(response.data.sample.expect("sample").win_rate, None);
    assert_eq!(response.data.names["god_1000"], "Future");
}
