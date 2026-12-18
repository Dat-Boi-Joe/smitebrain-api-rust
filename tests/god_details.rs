//! One god's detailed stats and the bulk god details through the public
//! client against a local mock server.
//!
//! `stats-god.god_18.rank-master` is a real, untrimmed
//! `GET /v1/stats/gods/god_18?rank=master` response recorded from release
//! `r1797556484-e85ff0bde96f4bb4`.
//!
//! `stats-god-details.rank-master.trimmed` is a real
//! `GET /v1/stats/god-details?rank=master` response from the same release,
//! trimmed because the full body is 2.7 MB: its `data` array was cut from 98
//! gods to 4, keeping their order and every field of each. The four are the
//! most played god (`god_45`, 463 games), the god of the single-god fixture
//! (`god_18`), and the two least played (`god_16`, 29 games, and `god_50`,
//! 5 games). `meta` is untouched, so it still counts 98 gods and names the
//! IDs of all of them.
//!
//! The `ETag` and `Cache-Control` values are the ones the real API sent with
//! each body.
//!
//! To check the types against a full, untrimmed recording, point
//! `SMITEBRAIN_GOD_DETAILS_SNAPSHOT` at one and run
//! `cargo test --test god_details -- --ignored`.

use std::time::Duration;

use smitebrain_api::{
    BulkGodDetailsOptions, Client, EquipmentType, GodStatsDetailOptions, Rank, Revalidated, Role,
    RoleFilter, StatsWindow,
};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const GOD_DETAIL: &str =
    include_str!("fixtures/stats-god.god_18.rank-master.r1797556484-e85ff0bde96f4bb4.json");
const BULK_DETAILS: &str = include_str!(
    "fixtures/stats-god-details.rank-master.trimmed.r1797556484-e85ff0bde96f4bb4.json"
);
const MANIFEST: &str = include_str!("fixtures/manifest.r1797556484-e85ff0bde96f4bb4.json");
/// The release the fixtures were recorded from.
const RELEASE: &str = "r1797556484-e85ff0bde96f4bb4";
/// The `ETag` headers the real API sent with each body, quotes included.
const GOD_DETAIL_ETAG: &str =
    "\"dfc0380e6928efb186191c555ae1b9b855a36505dc5f0f8ea977127c39ca723b\"";
const BULK_DETAILS_ETAG: &str =
    "\"aff649e1f6d7b342f5c915fcc2c630226794a72d84db47eb7176b60fc198a5e3\"";
/// The `Cache-Control` header the real API sent with both bodies.
const CACHE_CONTROL: &str = "public, max-age=300";

const GOD_DETAIL_PATH: &str = "/v1/stats/gods/god_18";
const BULK_DETAILS_PATH: &str = "/v1/stats/god-details";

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

async fn server_with_god_detail() -> MockServer {
    server_with(GOD_DETAIL_ETAG, GOD_DETAIL).await
}

async fn server_with_bulk_details() -> MockServer {
    server_with(BULK_DETAILS_ETAG, BULK_DETAILS).await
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

/// The path and query string of the only request the server received. The
/// path is as it went over the wire, percent-encoding included.
async fn only_request(server: &MockServer) -> (String, Option<String>) {
    let requests = server.received_requests().await.expect("recording is on");
    assert_eq!(requests.len(), 1);
    let url = &requests[0].url;
    (url.path().to_owned(), url.query().map(str::to_owned))
}

/// The query string of every request the server received, in order.
async fn all_queries(server: &MockServer) -> Vec<Option<String>> {
    let requests = server.received_requests().await.expect("recording is on");
    requests
        .iter()
        .map(|request| request.url.query().map(str::to_owned))
        .collect()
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

// ---------------------------------------------------------------------------
// One god: GET /v1/stats/gods/{god}
// ---------------------------------------------------------------------------

#[tokio::test]
async fn god_stats_detail_has_the_gods_totals_roles_and_averages() {
    let server = server_with_god_detail().await;
    let client = client_for(&server);

    let detail = client
        .god_stats_detail("god_18", Rank::Master, GodStatsDetailOptions::default())
        .await
        .expect("god detail should load")
        .data;

    let totals = &detail.god.totals;
    assert_eq!(totals.god, "god_18");
    assert_eq!(totals.games, 89);
    assert_eq!(totals.wins, 46);
    assert_eq!(totals.win_rate, Some(0.5169));
    assert_eq!(totals.win_rate_lower_bound, Some(0.4145));
    assert_eq!(totals.win_rate_upper_bound, Some(0.6178));
    assert_eq!(totals.pick_rate, Some(0.0386));

    assert_eq!(totals.roles.len(), 3);
    assert_eq!(totals.roles[0].role, Role::Solo);
    assert_eq!(totals.roles[0].games, 52);
    assert_eq!(totals.roles[0].wins, 26);
    assert_eq!(totals.roles[0].win_rate, Some(0.5));
    assert_eq!(totals.roles[0].share, Some(0.5843));
    assert_eq!(totals.roles[2].role, Role::Support);
    assert_eq!(totals.roles[2].games, 14);

    assert_eq!(totals.averages.kills, Some(8.1));
    assert_eq!(totals.averages.deaths, Some(5.0));
    assert_eq!(totals.averages.damage_mitigated, Some(62429.1));
}

#[tokio::test]
async fn god_stats_detail_lists_aspects_with_no_aspect_as_none() {
    let server = server_with_god_detail().await;
    let client = client_for(&server);

    let god = client
        .god_stats_detail("god_18", Rank::Master, GodStatsDetailOptions::default())
        .await
        .expect("god detail should load")
        .data
        .god;

    assert_eq!(god.aspects.len(), 2);
    let no_aspect = &god.aspects[0];
    assert_eq!(no_aspect.aspect, None);
    assert_eq!(no_aspect.games, 73);
    assert_eq!(no_aspect.wins, 36);
    assert_eq!(no_aspect.win_rate, Some(0.4932));
    assert_eq!(no_aspect.win_rate_lower_bound, Some(0.3817));
    assert_eq!(no_aspect.win_rate_upper_bound, Some(0.6053));
    assert_eq!(no_aspect.use_rate, Some(0.8202));
    let aspect = &god.aspects[1];
    assert_eq!(aspect.aspect.as_deref(), Some("aspect_27"));
    assert_eq!(aspect.games, 16);
    assert_eq!(aspect.use_rate, Some(0.1798));
    assert_eq!(god.unknown_aspect_games, 0);
}

#[tokio::test]
async fn god_stats_detail_lists_items_by_slot() {
    let server = server_with_god_detail().await;
    let client = client_for(&server);

    let god = client
        .god_stats_detail("god_18", Rank::Master, GodStatsDetailOptions::default())
        .await
        .expect("god detail should load")
        .data
        .god;

    assert_eq!(god.starters.len(), 7);
    let starter = &god.starters[0];
    assert_eq!(starter.item, "item_153");
    assert_eq!(starter.games, 30);
    assert_eq!(starter.wins, 16);
    assert_eq!(starter.win_rate, Some(0.5333));
    assert_eq!(starter.win_rate_lower_bound, Some(0.3614));
    assert_eq!(starter.win_rate_upper_bound, Some(0.6977));
    assert_eq!(starter.use_rate, Some(0.3371));
    assert_eq!(starter.upgrades_to.as_deref(), Some("item_163"));
    assert_eq!(starter.upgraded_games, 23);

    assert_eq!(god.relics.len(), 5);
    assert_eq!(god.relics[0].item, "item_101");
    assert_eq!(god.relics[0].games, 25);
    assert_eq!(god.relics[0].wins, 10);
    assert_eq!(god.relics[0].win_rate, Some(0.4));
    assert_eq!(god.relics[0].use_rate, Some(0.2809));

    assert_eq!(god.curios.len(), 3);
    assert_eq!(god.curios[0].item, "item_221");
    assert_eq!(god.curios[0].games, 82);
    assert_eq!(god.curios[0].use_rate, Some(0.9213));

    assert_eq!(god.core.len(), 10);
    let core = &god.core[0];
    assert_eq!(core.item, "item_110");
    assert_eq!(core.games, 50);
    assert_eq!(core.wins, 26);
    assert_eq!(core.win_rate, Some(0.52));
    assert_eq!(core.win_rate_lower_bound, Some(0.3851));
    assert_eq!(core.win_rate_upper_bound, Some(0.652));
    assert_eq!(core.use_rate, Some(0.5618));
    assert_eq!(core.kind, EquipmentType::Item);
    assert_eq!(core.tier, Some(3));
}

#[tokio::test]
async fn god_stats_detail_lists_matchups_against_enemy_gods() {
    let server = server_with_god_detail().await;
    let client = client_for(&server);

    let god = client
        .god_stats_detail("god_18", Rank::Master, GodStatsDetailOptions::default())
        .await
        .expect("god detail should load")
        .data
        .god;

    assert_eq!(god.matchups.len(), 10);
    let matchup = &god.matchups[0];
    assert_eq!(matchup.opponent, "god_83");
    assert_eq!(matchup.games, 19);
    assert_eq!(matchup.wins, 8);
    assert_eq!(matchup.win_rate, Some(0.4211));
    assert_eq!(matchup.win_rate_lower_bound, Some(0.2314));
    assert_eq!(matchup.win_rate_upper_bound, Some(0.6372));
    assert_eq!(matchup.delta, Some(-0.0958));
    assert_eq!(matchup.opponent_role, Some(Role::Solo));
    assert_eq!(god.matchups[1].opponent, "god_45");
    assert_eq!(god.matchups[1].delta, Some(0.1302));
    assert_eq!(god.matchups[1].opponent_role, Some(Role::Carry));
}

#[tokio::test]
async fn god_stats_detail_describes_its_cohort_and_counts_each_list() {
    let server = server_with_god_detail().await;
    let client = client_for(&server);

    let detail = client
        .god_stats_detail("god_18", Rank::Master, GodStatsDetailOptions::default())
        .await
        .expect("god detail should load")
        .data;

    assert_eq!(detail.computed_at.as_deref(), Some("2026-12-18T01:14:44Z"));

    let sample = detail.sample.expect("sample");
    assert_eq!(sample.matches, 2318);
    assert_eq!(sample.games, 13744);
    assert_eq!(sample.wins, 7147);
    assert_eq!(sample.win_rate, Some(0.52));
    assert_eq!(sample.players_per_match, 5.954);

    let count = detail.count.expect("count");
    assert_eq!((count.aspects.matched, count.aspects.returned), (2, 2));
    assert_eq!((count.starters.matched, count.starters.returned), (7, 7));
    assert_eq!((count.relics.matched, count.relics.returned), (5, 5));
    assert_eq!((count.curios.matched, count.curios.returned), (3, 3));
    assert_eq!((count.core.matched, count.core.returned), (64, 10));
    assert_eq!((count.matchups.matched, count.matchups.returned), (90, 10));

    assert_eq!(detail.names["god_18"], "Achilles");
    assert_eq!(detail.names["aspect_27"], "Aspect of Prowess");
    assert_eq!(detail.names["item_153"], "Bluestone Pendant");
    assert_eq!(detail.names["god_83"], "Sun Wukong");
}

#[tokio::test]
async fn god_stats_detail_response_carries_release_etag_and_cache_lifetime() {
    let server = server_with_god_detail().await;
    let client = client_for(&server);

    let response = client
        .god_stats_detail("god_18", Rank::Master, GodStatsDetailOptions::default())
        .await
        .expect("god detail should load");

    assert_eq!(response.release, RELEASE);
    assert_eq!(response.etag.as_deref(), Some(GOD_DETAIL_ETAG));
    assert_eq!(response.cache_lifetime, Some(Duration::from_secs(300)));
}

#[tokio::test]
async fn god_stats_detail_with_default_options_sends_only_the_required_rank() {
    let server = server_with_god_detail().await;
    let client = client_for(&server);

    client
        .god_stats_detail("god_18", Rank::Master, GodStatsDetailOptions::default())
        .await
        .expect("god detail should load");

    let (path, query) = only_request(&server).await;
    assert_eq!(path, GOD_DETAIL_PATH);
    assert_eq!(query.as_deref(), Some("rank=master"));
}

#[tokio::test]
async fn god_stats_detail_sends_every_option_with_the_value_the_api_documents() {
    let server = server_with_god_detail().await;
    let client = client_for(&server);
    let options = GodStatsDetailOptions::new()
        .role(Role::Jungle)
        .window(StatsWindow::Days30)
        .min_games(50)
        .limit(25)
        .include_components(true)
        .release(RELEASE);

    client
        .god_stats_detail("god_18", Rank::Demigod, options)
        .await
        .expect("god detail should load");

    let (path, query) = only_request(&server).await;
    assert_eq!(path, GOD_DETAIL_PATH);
    assert_eq!(
        query.as_deref(),
        Some(
            "rank=demigod&role=jungle&window=30d&minGames=50&limit=25&includeComponents=true\
             &release=r1797556484-e85ff0bde96f4bb4"
        )
    );
}

#[tokio::test]
async fn god_stats_detail_can_ask_for_the_gods_main_role_or_exclude_components() {
    let server = server_with_god_detail().await;
    let client = client_for(&server);
    let requests_to_make = [
        (
            Rank::Obsidian,
            GodStatsDetailOptions::new().role(RoleFilter::Main),
            "rank=obsidian&role=main",
        ),
        (
            Rank::Master,
            GodStatsDetailOptions::new().role(RoleFilter::Only(Role::Support)),
            "rank=master&role=support",
        ),
        (
            Rank::Master,
            GodStatsDetailOptions::new().include_components(false),
            "rank=master&includeComponents=false",
        ),
        (
            Rank::Master,
            GodStatsDetailOptions::new().window(StatsWindow::Patch("ob49".to_owned())),
            "rank=master&window=ob49",
        ),
    ];

    for (rank, options, _) in &requests_to_make {
        client
            .god_stats_detail("god_18", *rank, options.clone())
            .await
            .expect("god detail should load");
    }

    let expected: Vec<Option<String>> = requests_to_make
        .iter()
        .map(|(_, _, query)| Some((*query).to_owned()))
        .collect();
    assert_eq!(all_queries(&server).await, expected);
}

#[tokio::test]
async fn god_stats_detail_puts_a_name_in_the_path_as_one_encoded_segment() {
    let server = server_with_god_detail().await;
    let client = client_for(&server);
    let gods = [
        ("Thor", "/v1/stats/gods/Thor"),
        ("Hua Mulan", "/v1/stats/gods/Hua%20Mulan"),
        ("hua-mulan", "/v1/stats/gods/hua-mulan"),
        ("a/b?c#d", "/v1/stats/gods/a%2Fb%3Fc%23d"),
    ];

    for (god, _) in gods {
        client
            .god_stats_detail(god, Rank::Master, GodStatsDetailOptions::default())
            .await
            .expect("god detail should load");
    }

    let requests = server.received_requests().await.expect("recording is on");
    let received: Vec<(&str, Option<&str>)> = requests
        .iter()
        .map(|request| (request.url.path(), request.url.query()))
        .collect();
    let expected: Vec<(&str, Option<&str>)> = gods
        .iter()
        .map(|(_, path)| (*path, Some("rank=master")))
        .collect();
    assert_eq!(received, expected);
}

#[tokio::test]
async fn god_stats_detail_sends_a_prior_etag_and_reports_not_modified() {
    let server = revalidating_server(GOD_DETAIL_PATH, GOD_DETAIL_ETAG, GOD_DETAIL).await;
    let client = client_for(&server);

    let outcome = client
        .god_stats_detail("god_18", Rank::Master, GodStatsDetailOptions::default())
        .if_none_match(GOD_DETAIL_ETAG)
        .await
        .expect("a 304 is not an error");

    let Revalidated::NotModified(not_modified) = outcome else {
        panic!("expected not modified, got {outcome:?}");
    };
    assert_eq!(not_modified.etag.as_deref(), Some(GOD_DETAIL_ETAG));
    assert_eq!(not_modified.cache_lifetime, Some(Duration::from_secs(300)));
    assert_eq!(
        only_if_none_match(&server).await.as_deref(),
        Some(GOD_DETAIL_ETAG)
    );
    let (path, query) = only_request(&server).await;
    assert_eq!(path, GOD_DETAIL_PATH);
    assert_eq!(query.as_deref(), Some("rank=master"));
}

#[tokio::test]
async fn god_stats_detail_with_a_stale_etag_returns_fresh_data() {
    let server = revalidating_server(GOD_DETAIL_PATH, GOD_DETAIL_ETAG, GOD_DETAIL).await;
    let client = client_for(&server);

    let outcome = client
        .god_stats_detail("god_18", Rank::Master, GodStatsDetailOptions::default())
        .if_none_match(BULK_DETAILS_ETAG)
        .await
        .expect("god detail should load");

    let Revalidated::Fresh(response) = outcome else {
        panic!("expected fresh data, got {outcome:?}");
    };
    assert_eq!(response.data.god.totals.god, "god_18");
    assert_eq!(response.etag.as_deref(), Some(GOD_DETAIL_ETAG));
    assert_eq!(
        only_if_none_match(&server).await.as_deref(),
        Some(BULK_DETAILS_ETAG)
    );
}

/// Hand-written body, not a recording: fields and enum values the API might
/// add later must not break decoding. It is also the documented shape of a
/// known god without games: zero counts, null rates and empty lists, plus the
/// nullable fields the recordings never show as null.
#[tokio::test]
async fn god_stats_detail_tolerates_unknown_fields_unknown_enum_values_and_nulls() {
    let body = r#"{
        "data": {
            "god": "god_1000", "games": 0, "wins": 0,
            "winRate": null, "winRateLowerBound": null, "winRateUpperBound": null,
            "pickRate": null,
            "roles": [],
            "averages": {
                "kills": null, "deaths": null, "assists": null, "damage": null,
                "damageMitigated": null, "damageTaken": null
            },
            "aspects": [{
                "aspect": null, "games": 0, "wins": 0, "winRate": null,
                "winRateLowerBound": null, "winRateUpperBound": null, "useRate": null,
                "anAspectFieldFromTheFuture": 1
            }],
            "unknownAspectGames": 3,
            "starters": [{
                "item": "item_1000", "games": 0, "wins": 0, "winRate": null,
                "winRateLowerBound": null, "winRateUpperBound": null, "useRate": null,
                "upgradesTo": null, "upgradedGames": 0, "aStarterFieldFromTheFuture": []
            }],
            "relics": [],
            "curios": [{
                "item": "item_1001", "games": 0, "wins": 0, "winRate": null,
                "winRateLowerBound": null, "winRateUpperBound": null, "useRate": null,
                "anItemFieldFromTheFuture": "x"
            }],
            "core": [{
                "item": "item_1002", "games": 0, "wins": 0, "winRate": null,
                "winRateLowerBound": null, "winRateUpperBound": null, "useRate": null,
                "type": "trinket", "tier": null, "aCoreFieldFromTheFuture": {}
            }, {
                "item": "item_1003", "games": 1, "wins": 1, "winRate": 1,
                "winRateLowerBound": 0.2065, "winRateUpperBound": 1, "useRate": 1,
                "type": "god-item", "tier": 0
            }],
            "matchups": [{
                "opponent": "god_1001", "games": 0, "wins": 0, "winRate": null,
                "winRateLowerBound": null, "winRateUpperBound": null,
                "delta": null, "opponentRole": null, "aMatchupFieldFromTheFuture": 2
            }, {
                "opponent": "god_1002", "games": 1, "wins": 0, "winRate": 0,
                "winRateLowerBound": 0, "winRateUpperBound": 0.7935,
                "delta": -0.5, "opponentRole": "roamer"
            }],
            "consumables": [{"item": "item_9"}]
        },
        "meta": {
            "release": "r1797556484-e85ff0bde96f4bb4",
            "computedAt": "2026-12-18T01:14:44Z",
            "requested": {"input": "futu", "id": "god_1000", "name": "Future"},
            "notes": [{"code": "a_code_from_the_future", "message": "Hello."}],
            "scope": {"rank": {"id": "master", "minSr": 4400}, "role": null},
            "sample": {
                "matches": 0, "games": 0, "wins": 0, "winRate": null, "playersPerMatch": 0
            },
            "count": {
                "aspects": {"matched": 1, "returned": 1},
                "starters": {"matched": 1, "returned": 1},
                "relics": {"matched": 0, "returned": 0},
                "curios": {"matched": 1, "returned": 1},
                "core": {"matched": 2, "returned": 2},
                "matchups": {"matched": 2, "returned": 2},
                "consumables": {"matched": 1, "returned": 1}
            },
            "names": {"god_1000": "Future"},
            "aMetaFieldFromTheFuture": [1, 2, 3]
        },
        "aNewTopLevelField": "ignored"
    }"#;
    let server = server_with("\"hand-written\"", body).await;
    let client = client_for(&server);

    let response = client
        .god_stats_detail("Future", Rank::Master, GodStatsDetailOptions::default())
        .await
        .expect("god detail should load");

    assert_eq!(response.release, RELEASE);
    let god = &response.data.god;
    assert_eq!(god.totals.god, "god_1000");
    assert_eq!(god.totals.games, 0);
    assert_eq!(god.totals.win_rate, None);
    assert_eq!(god.totals.pick_rate, None);
    assert!(god.totals.roles.is_empty());
    assert_eq!(god.totals.averages.kills, None);

    assert_eq!(god.aspects[0].aspect, None);
    assert_eq!(god.aspects[0].win_rate, None);
    assert_eq!(god.aspects[0].use_rate, None);
    assert_eq!(god.unknown_aspect_games, 3);
    assert_eq!(god.starters[0].use_rate, None);
    assert_eq!(god.starters[0].upgrades_to, None);
    assert!(god.relics.is_empty());
    assert_eq!(god.curios[0].win_rate_upper_bound, None);
    assert_eq!(
        god.core[0].kind,
        EquipmentType::Unknown("trinket".to_owned())
    );
    assert_eq!(god.core[0].tier, None);
    assert_eq!(god.core[1].kind, EquipmentType::GodItem);
    assert_eq!(god.core[1].tier, Some(0));
    assert_eq!(god.matchups[0].delta, None);
    assert_eq!(god.matchups[0].opponent_role, None);
    assert_eq!(
        god.matchups[1].opponent_role,
        Some(Role::Unknown("roamer".to_owned()))
    );

    assert_eq!(response.data.sample.expect("sample").win_rate, None);
    assert_eq!(response.data.count.expect("count").core.matched, 2);
    assert_eq!(response.data.names["god_1000"], "Future");
}

// ---------------------------------------------------------------------------
// Every god: GET /v1/stats/god-details
// ---------------------------------------------------------------------------

#[tokio::test]
async fn bulk_god_details_returns_details_for_every_god_in_the_response() {
    let server = server_with_bulk_details().await;
    let client = client_for(&server);

    let details = client
        .bulk_god_details(Rank::Master, BulkGodDetailsOptions::default())
        .await
        .expect("god details should load")
        .data;

    let gods: Vec<(&str, u64)> = details
        .gods
        .iter()
        .map(|god| (god.totals.god.as_str(), god.totals.games))
        .collect();
    assert_eq!(
        gods,
        [
            ("god_45", 463),
            ("god_18", 89),
            ("god_16", 29),
            ("god_50", 5)
        ]
    );
    // How many rows of each list the four gods carry in the fixture.
    let list_lengths: Vec<[usize; 7]> = details
        .gods
        .iter()
        .map(|god| {
            [
                god.totals.roles.len(),
                god.aspects.len(),
                god.starters.len(),
                god.relics.len(),
                god.curios.len(),
                god.core.len(),
                god.matchups.len(),
            ]
        })
        .collect();
    assert_eq!(
        list_lengths,
        [
            [5, 2, 8, 5, 3, 83, 97],
            [3, 2, 7, 5, 3, 87, 90],
            [3, 1, 4, 5, 2, 47, 67],
            [1, 1, 1, 2, 2, 14, 24],
        ]
    );
}

#[tokio::test]
async fn bulk_god_details_carry_each_gods_totals_aspects_items_and_matchups() {
    let server = server_with_bulk_details().await;
    let client = client_for(&server);

    let details = client
        .bulk_god_details(Rank::Master, BulkGodDetailsOptions::default())
        .await
        .expect("god details should load")
        .data;

    let most_played = &details.gods[0];
    assert_eq!(most_played.totals.wins, 237);
    assert_eq!(most_played.totals.win_rate, Some(0.5119));
    assert_eq!(most_played.totals.pick_rate, Some(0.2006));
    assert_eq!(most_played.totals.roles[0].role, Role::Carry);
    assert_eq!(most_played.totals.roles[0].share, Some(0.7063));
    assert_eq!(most_played.totals.averages.damage, Some(33031.0));
    assert_eq!(most_played.aspects[0].aspect, None);
    assert_eq!(most_played.aspects[0].games, 284);
    assert_eq!(most_played.aspects[1].aspect.as_deref(), Some("aspect_73"));
    assert_eq!(most_played.aspects[1].use_rate, Some(0.3866));
    assert_eq!(most_played.unknown_aspect_games, 0);
    assert_eq!(most_played.starters[0].item, "item_184");
    assert_eq!(
        most_played.starters[0].upgrades_to.as_deref(),
        Some("item_185")
    );
    assert_eq!(most_played.starters[0].upgraded_games, 168);
    assert_eq!(most_played.relics[0].item, "item_46");
    assert_eq!(most_played.relics[0].use_rate, Some(0.5205));
    assert_eq!(most_played.curios[0].item, "item_221");
    assert_eq!(most_played.curios[0].games, 333);
    assert_eq!(most_played.core[0].item, "item_103");
    assert_eq!(most_played.core[0].kind, EquipmentType::Item);
    assert_eq!(most_played.core[0].tier, Some(3));
    assert_eq!(most_played.matchups[0].opponent, "god_46");
    assert_eq!(most_played.matchups[0].delta, Some(0.0033));
    assert_eq!(most_played.matchups[0].opponent_role, Some(Role::Carry));

    // Bulk details keep every tier, components and untiered items included.
    let item = |id: &str| {
        most_played
            .core
            .iter()
            .find(|core| core.item == id)
            .unwrap_or_else(|| panic!("{id} should be in the core list"))
    };
    assert_eq!(item("item_3").tier, Some(1));
    assert_eq!(item("item_265").tier, Some(2));
    assert_eq!(item("item_121").tier, None);

    // The least played god: a handful of games, whole-number rates.
    let least_played = &details.gods[3];
    assert_eq!(least_played.totals.wins, 2);
    assert_eq!(least_played.totals.win_rate, Some(0.4));
    assert_eq!(least_played.totals.win_rate_lower_bound, Some(0.1176));
    assert_eq!(least_played.totals.roles[0].share, Some(1.0));
    assert_eq!(least_played.aspects[0].use_rate, Some(1.0));
    assert_eq!(least_played.starters[0].upgraded_games, 4);
    assert_eq!(least_played.curios[1].win_rate, Some(0.0));
    assert_eq!(least_played.matchups[0].opponent, "god_98");
    assert_eq!(least_played.matchups[0].games, 2);
    assert_eq!(least_played.matchups[0].opponent_role, Some(Role::Jungle));
}

#[tokio::test]
async fn bulk_god_details_describe_the_cohort_they_were_drawn_from() {
    let server = server_with_bulk_details().await;
    let client = client_for(&server);

    let details = client
        .bulk_god_details(Rank::Master, BulkGodDetailsOptions::default())
        .await
        .expect("god details should load")
        .data;

    assert_eq!(details.computed_at.as_deref(), Some("2026-12-18T01:14:44Z"));
    let sample = details.sample.expect("sample");
    assert_eq!(sample.matches, 2318);
    assert_eq!(sample.games, 13744);
    assert_eq!(sample.players_per_match, 5.954);
    // The fixture's `meta` is untrimmed: it counts and names all 98 gods.
    let count = details.count.expect("count");
    assert_eq!((count.matched, count.returned), (98, 98));
    assert_eq!(details.names["god_45"], "Hachiman");
    assert_eq!(details.names["god_50"], "Hou Yi");
    assert_eq!(details.names["item_221"], "Bifrost Shard");
}

#[tokio::test]
async fn bulk_god_details_response_carries_release_etag_and_cache_lifetime() {
    let server = server_with_bulk_details().await;
    let client = client_for(&server);

    let response = client
        .bulk_god_details(Rank::Master, BulkGodDetailsOptions::default())
        .await
        .expect("god details should load");

    assert_eq!(response.release, RELEASE);
    assert_eq!(response.etag.as_deref(), Some(BULK_DETAILS_ETAG));
    assert_eq!(response.cache_lifetime, Some(Duration::from_secs(300)));
}

#[tokio::test]
async fn bulk_god_details_with_default_options_sends_only_the_required_rank() {
    let server = server_with_bulk_details().await;
    let client = client_for(&server);

    client
        .bulk_god_details(Rank::Master, BulkGodDetailsOptions::default())
        .await
        .expect("god details should load");

    let (path, query) = only_request(&server).await;
    assert_eq!(path, BULK_DETAILS_PATH);
    assert_eq!(query.as_deref(), Some("rank=master"));
}

#[tokio::test]
async fn bulk_god_details_sends_every_option_with_the_value_the_api_documents() {
    let server = server_with_bulk_details().await;
    let client = client_for(&server);
    let options = BulkGodDetailsOptions::new()
        .role(Role::Mid)
        .window(StatsWindow::PreviousPatch)
        .min_games(20)
        .limit(5)
        .release(RELEASE);

    client
        .bulk_god_details(Rank::Obsidian, options)
        .await
        .expect("god details should load");

    let (path, query) = only_request(&server).await;
    assert_eq!(path, BULK_DETAILS_PATH);
    assert_eq!(
        query.as_deref(),
        Some(
            "rank=obsidian&role=mid&window=previous-patch&minGames=20&limit=5\
             &release=r1797556484-e85ff0bde96f4bb4"
        )
    );
}

/// The manifest lists a ready-made URL for each rank and role under
/// `bulk.godDetails`. The method must ask for the same thing: the same path
/// and the same parameters, whatever their order.
#[tokio::test]
async fn bulk_god_details_makes_the_request_the_manifest_lists_for_a_rank_and_role() {
    /// A URL's path and its query parameters in a fixed order.
    fn shape(url: &reqwest::Url) -> (String, Vec<(String, String)>) {
        let mut pairs: Vec<(String, String)> = url.query_pairs().into_owned().collect();
        pairs.sort();
        (url.path().to_owned(), pairs)
    }
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(MANIFEST, "application/json"))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(BULK_DETAILS_PATH))
        .respond_with(ResponseTemplate::new(200).set_body_raw(BULK_DETAILS, "application/json"))
        .mount(&server)
        .await;
    let client = client_for(&server);
    let manifest = client.manifest().await.expect("manifest should load");
    let listed = |rank: &str, role: &str| {
        let url = &manifest.data.bulk.god_details[rank][role];
        shape(&reqwest::Url::parse(url).expect("the manifest lists URLs"))
    };
    // The manifest pins its URLs to the release and names the patch itself.
    let pinned = || {
        BulkGodDetailsOptions::new()
            .window(StatsWindow::Patch(manifest.data.current_patch.clone()))
            .release(manifest.release.clone())
    };

    client
        .bulk_god_details(Rank::Master, pinned())
        .await
        .expect("god details should load");
    client
        .bulk_god_details(Rank::Demigod, pinned().role(Role::Jungle))
        .await
        .expect("god details should load");

    let requests = server.received_requests().await.expect("recording is on");
    let sent: Vec<_> = requests[1..]
        .iter()
        .map(|request| shape(&request.url))
        .collect();
    assert_eq!(sent, [listed("master", "all"), listed("demigod", "jungle")]);
    assert_eq!(sent[1].1.len(), 4, "rank, role, window and release");
}

#[tokio::test]
async fn bulk_god_details_sends_a_prior_etag_and_reports_not_modified() {
    let server = revalidating_server(BULK_DETAILS_PATH, BULK_DETAILS_ETAG, BULK_DETAILS).await;
    let client = client_for(&server);

    let outcome = client
        .bulk_god_details(Rank::Master, BulkGodDetailsOptions::default())
        .if_none_match(BULK_DETAILS_ETAG)
        .await
        .expect("a 304 is not an error");

    let Revalidated::NotModified(not_modified) = outcome else {
        panic!("expected not modified");
    };
    assert_eq!(not_modified.etag.as_deref(), Some(BULK_DETAILS_ETAG));
    assert_eq!(not_modified.cache_lifetime, Some(Duration::from_secs(300)));
    assert_eq!(
        only_if_none_match(&server).await.as_deref(),
        Some(BULK_DETAILS_ETAG)
    );
    let (path, query) = only_request(&server).await;
    assert_eq!(path, BULK_DETAILS_PATH);
    assert_eq!(query.as_deref(), Some("rank=master"));
}

#[tokio::test]
async fn bulk_god_details_with_a_stale_etag_returns_fresh_data() {
    let server = revalidating_server(BULK_DETAILS_PATH, BULK_DETAILS_ETAG, BULK_DETAILS).await;
    let client = client_for(&server);

    let outcome = client
        .bulk_god_details(Rank::Master, BulkGodDetailsOptions::default())
        .if_none_match(GOD_DETAIL_ETAG)
        .await
        .expect("god details should load");

    let Revalidated::Fresh(response) = outcome else {
        panic!("expected fresh data");
    };
    assert_eq!(response.data.gods.len(), 4);
    assert_eq!(response.etag.as_deref(), Some(BULK_DETAILS_ETAG));
    assert_eq!(
        only_if_none_match(&server).await.as_deref(),
        Some(GOD_DETAIL_ETAG)
    );
}

/// Hand-written body, not a recording: fields and enum values the API might
/// add later must not break decoding.
#[tokio::test]
async fn bulk_god_details_tolerate_unknown_fields_and_unknown_enum_values() {
    let body = r#"{
        "data": [{
            "god": "god_1000", "games": 1, "wins": 1,
            "winRate": 1, "winRateLowerBound": 0.2065, "winRateUpperBound": 1,
            "pickRate": 0.0004,
            "roles": [{
                "role": "roamer", "games": 1, "wins": 1, "winRate": 1,
                "winRateLowerBound": 0.2065, "winRateUpperBound": 1, "share": 1
            }],
            "averages": {"kills": 1, "healing": 12.5},
            "aspects": [], "unknownAspectGames": 1,
            "starters": [], "relics": [], "curios": [],
            "core": [{
                "item": "item_1002", "games": 1, "wins": 1, "winRate": 1,
                "winRateLowerBound": 0.2065, "winRateUpperBound": 1, "useRate": 1,
                "type": "trinket", "tier": 4
            }],
            "matchups": [{
                "opponent": "god_1001", "games": 1, "wins": 1, "winRate": 1,
                "winRateLowerBound": 0.2065, "winRateUpperBound": 1,
                "delta": 0, "opponentRole": "roamer"
            }],
            "tier": "S"
        }],
        "meta": {
            "release": "r1797556484-e85ff0bde96f4bb4",
            "computedAt": "2026-12-18T01:14:44Z",
            "sample": {
                "matches": 1, "games": 1, "wins": 1, "winRate": 1, "playersPerMatch": 1,
                "aSampleFieldFromTheFuture": true
            },
            "count": {"matched": 1, "returned": 1, "skipped": 0},
            "names": {"god_1000": "Future"},
            "aMetaFieldFromTheFuture": [1, 2, 3]
        }
    }"#;
    let server = server_with("\"hand-written\"", body).await;
    let client = client_for(&server);

    let response = client
        .bulk_god_details(Rank::Master, BulkGodDetailsOptions::default())
        .await
        .expect("god details should load");

    assert_eq!(response.release, RELEASE);
    let god = &response.data.gods[0];
    assert_eq!(god.totals.god, "god_1000");
    assert_eq!(god.totals.roles[0].role, Role::Unknown("roamer".to_owned()));
    assert_eq!(god.totals.averages.kills, Some(1.0));
    assert_eq!(god.totals.averages.deaths, None);
    assert_eq!(god.unknown_aspect_games, 1);
    assert_eq!(
        god.core[0].kind,
        EquipmentType::Unknown("trinket".to_owned())
    );
    assert_eq!(god.core[0].tier, Some(4));
    assert_eq!(
        god.matchups[0].opponent_role,
        Some(Role::Unknown("roamer".to_owned()))
    );
}

/// The types against a full, untrimmed recording of
/// `GET /v1/stats/god-details`, which is too large to commit. Set
/// `SMITEBRAIN_GOD_DETAILS_SNAPSHOT` to the path of one to run this; without
/// it the test passes without checking anything.
#[tokio::test]
#[ignore = "needs SMITEBRAIN_GOD_DETAILS_SNAPSHOT to point at a full recording"]
async fn bulk_god_details_decode_a_full_recorded_response() {
    let Some(snapshot) = std::env::var_os("SMITEBRAIN_GOD_DETAILS_SNAPSHOT") else {
        return;
    };
    let body = std::fs::read_to_string(&snapshot).expect("the snapshot should be readable");
    let server = server_with(BULK_DETAILS_ETAG, &body).await;
    let client = client_for(&server);

    let details = client
        .bulk_god_details(Rank::Master, BulkGodDetailsOptions::default())
        .await
        .expect("the full god details should decode")
        .data;

    // No limit was sent, so every god the API counted must have decoded.
    let count = details.count.expect("count");
    assert_eq!(details.gods.len() as u64, count.returned);
    assert_eq!(count.matched, count.returned);
    assert!(!details.gods.is_empty());
    for god in &details.gods {
        let id = &god.totals.god;
        assert!(details.names.contains_key(id), "{id} has no name");
        assert!(god.totals.games > 0, "{id} is listed without games");
        assert!(!god.core.is_empty(), "{id} has no core items");
        assert!(!god.matchups.is_empty(), "{id} has no matchups");
    }
    // Row totals, to compare with a count made straight from the JSON.
    let rows = |list: fn(&smitebrain_api::GodDetail) -> usize| -> usize {
        details.gods.iter().map(list).sum()
    };
    println!(
        "decoded {} gods from {} bytes: {} roles, {} aspects, {} starters, {} relics, \
         {} curios, {} core items ({} untiered), {} matchups, {} names",
        details.gods.len(),
        body.len(),
        rows(|god| god.totals.roles.len()),
        rows(|god| god.aspects.len()),
        rows(|god| god.starters.len()),
        rows(|god| god.relics.len()),
        rows(|god| god.curios.len()),
        rows(|god| god.core.len()),
        rows(|god| god.core.iter().filter(|item| item.tier.is_none()).count()),
        rows(|god| god.matchups.len()),
        details.names.len(),
    );
}
