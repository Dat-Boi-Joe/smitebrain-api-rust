//! The patch list and the rank ladder through the public client against a
//! local mock server.
//!
//! The fixtures are real, untrimmed `GET /v1/patches`, `GET /v1/ranks` and
//! `GET /v1/ranks?sr=4500` responses recorded from release
//! `r1797556484-e85ff0bde96f4bb4`. The `ETag` and `Cache-Control` values are
//! the ones the real API sent with them, in its `200` and `304` replies
//! alike.
//!
//! The recordings hold no value this crate does not know, so the tolerance
//! tests serve small hand-written bodies instead; each says so.

use std::time::Duration;

use smitebrain_api::{
    Client, Error, ErrorCode, LadderRank, Patch, PatchesOptions, Rank, RanksOptions, Revalidated,
    StatsRank,
};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const PATCHES: &str = include_str!("fixtures/patches.r1797556484-e85ff0bde96f4bb4.json");
const RANKS: &str = include_str!("fixtures/ranks.r1797556484-e85ff0bde96f4bb4.json");
const RANKS_SR_4500: &str =
    include_str!("fixtures/ranks.sr-4500.r1797556484-e85ff0bde96f4bb4.json");
/// A real `404` from the API for a pin to a release that never existed.
const UNKNOWN_RELEASE: &str = include_str!("fixtures/error.unknown-release.json");
/// The release the fixtures were recorded from.
const RELEASE: &str = "r1797556484-e85ff0bde96f4bb4";
/// The `ETag` headers the real API sent with each fixture, quotes included.
const PATCHES_ETAG: &str = "\"03239aad9307e7c3251c1372d1245d262a0b4ccf06361e66c60d7587ce571286\"";
const RANKS_ETAG: &str = "\"69ecaf8616630e842f971f86fc1daa09816e49872e6cbccf50a8245c914a3733\"";
const RANKS_SR_4500_ETAG: &str =
    "\"183a6f5c1868b1c137ef7a0c00a37ecdc21074ead79d9a9d36f47aa58364fb14\"";
/// The `Cache-Control` header the real API sent with every fixture.
const CACHE_CONTROL: &str = "public, max-age=300";

fn client_for(server: &MockServer) -> Client {
    Client::builder().base_url(server.uri()).build()
}

/// A server that answers like the real API: `304` with no body when
/// `If-None-Match` carries `etag`, the full `body` otherwise.
async fn server_with(endpoint: &str, etag: &str, body: &str) -> MockServer {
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

async fn server_with_patches() -> MockServer {
    server_with("/v1/patches", PATCHES_ETAG, PATCHES).await
}

async fn server_with_ranks() -> MockServer {
    server_with("/v1/ranks", RANKS_ETAG, RANKS).await
}

async fn server_with_ranks_for_sr_4500() -> MockServer {
    server_with("/v1/ranks", RANKS_SR_4500_ETAG, RANKS_SR_4500).await
}

/// A server that answers every GET with a hand-written body.
async fn server_answering_anything(body: &str) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(body, "application/json"))
        .mount(&server)
        .await;
    server
}

/// The path, query string and `If-None-Match` header of the only request the
/// server received.
async fn only_request(server: &MockServer) -> (String, Option<String>, Option<String>) {
    let requests = server.received_requests().await.expect("recording is on");
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    (
        request.url.path().to_owned(),
        request.url.query().map(str::to_owned),
        request
            .headers
            .get("if-none-match")
            .map(|value| value.to_str().expect("a text header").to_owned()),
    )
}

/// The IDs of the patches that pass `keep`, in the order the API listed them.
fn ids(patches: &[Patch], keep: impl Fn(&Patch) -> bool) -> Vec<&str> {
    patches
        .iter()
        .filter(|patch| keep(patch))
        .map(|patch| patch.id.as_str())
        .collect()
}

#[tokio::test]
async fn patches_lists_every_patch_with_its_dates_newest_first() {
    let server = server_with_patches().await;
    let client = client_for(&server);

    let patches = client
        .patches(PatchesOptions::default())
        .await
        .expect("patches should load")
        .data;

    assert_eq!(patches.len(), 51);

    // The live patch has no end yet.
    let live = &patches[0];
    assert_eq!(live.id, "ob50");
    assert_eq!(live.name, "Open Beta 50");
    assert_eq!(live.starts_at, "2026-12-15T11:30:00Z");
    assert_eq!(live.ends_at, None);
    assert_eq!(ids(&patches, |patch| patch.ends_at.is_none()), ["ob50"]);

    let previous = &patches[1];
    assert_eq!(previous.id, "ob49");
    assert_eq!(previous.name, "Open Beta 49");
    assert_eq!(previous.starts_at, "2026-12-01T11:30:00Z");
    assert_eq!(previous.ends_at.as_deref(), Some("2026-12-15T11:30:00Z"));

    let oldest = &patches[50];
    assert_eq!(oldest.id, "ca8");
    assert_eq!(oldest.name, "Closed Alpha 8");
    assert_eq!(oldest.starts_at, "2024-12-10T19:30:46Z");
    assert_eq!(oldest.ends_at.as_deref(), Some("2025-01-14T19:03:36Z"));
}

#[tokio::test]
async fn patches_say_which_have_stats_and_which_have_kept_builds() {
    let server = server_with_patches().await;
    let client = client_for(&server);

    let patches = client
        .patches(PatchesOptions::default())
        .await
        .expect("patches should load")
        .data;

    assert_eq!(ids(&patches, |patch| patch.stats_window), ["ob50", "ob49"]);
    assert_eq!(
        ids(&patches, |patch| patch.recent_builds),
        ["ob50", "ob49", "ob48"]
    );
    // Builds are kept for longer than stats are published.
    let ob48 = &patches[2];
    assert_eq!(ob48.id, "ob48");
    assert!(!ob48.stats_window);
    assert!(ob48.recent_builds);
    let ob47 = &patches[3];
    assert_eq!(ob47.id, "ob47");
    assert!(!ob47.stats_window);
    assert!(!ob47.recent_builds);
}

#[tokio::test]
async fn patches_response_carries_release_etag_and_cache_lifetime() {
    let server = server_with_patches().await;
    let client = client_for(&server);

    let response = client
        .patches(PatchesOptions::default())
        .await
        .expect("patches should load");

    assert_eq!(response.release, RELEASE);
    assert_eq!(response.etag.as_deref(), Some(PATCHES_ETAG));
    assert_eq!(response.cache_lifetime, Some(Duration::from_secs(300)));
}

#[tokio::test]
async fn patches_is_requested_from_v1_patches_with_no_query_string() {
    let server = server_with_patches().await;
    let client = client_for(&server);

    client
        .patches(PatchesOptions::default())
        .await
        .expect("patches should load");

    assert_eq!(
        only_request(&server).await,
        ("/v1/patches".to_owned(), None, None)
    );
}

#[tokio::test]
async fn patches_sends_a_pinned_release_as_the_release_parameter() {
    let server = server_with_patches().await;
    let client = client_for(&server);

    client
        .patches(PatchesOptions::new().release(RELEASE))
        .await
        .expect("patches should load");

    assert_eq!(
        only_request(&server).await,
        (
            "/v1/patches".to_owned(),
            Some(format!("release={RELEASE}")),
            None
        )
    );
}

#[tokio::test]
async fn patches_sends_the_prior_etag_and_reports_not_modified() {
    let server = server_with_patches().await;
    let client = client_for(&server);

    let outcome = client
        .patches(PatchesOptions::default())
        .if_none_match(PATCHES_ETAG)
        .await
        .expect("a 304 is not an error");

    assert_eq!(
        only_request(&server).await,
        (
            "/v1/patches".to_owned(),
            None,
            Some(PATCHES_ETAG.to_owned())
        )
    );
    let Revalidated::NotModified(not_modified) = outcome else {
        panic!("expected not modified, got {outcome:?}");
    };
    assert_eq!(not_modified.etag.as_deref(), Some(PATCHES_ETAG));
    assert_eq!(not_modified.cache_lifetime, Some(Duration::from_secs(300)));
}

/// Hand-written body, not a recording: fields the API might add later must
/// not break decoding.
#[tokio::test]
async fn unknown_patch_fields_are_tolerated() {
    let body = r#"{
        "data": [{
            "id": "ob51", "name": "Open Beta 51", "startsAt": "2026-12-29T11:30:00Z",
            "endsAt": null, "statsWindow": true, "recentBuilds": false,
            "aFieldFromTheFuture": {"nested": [1, 2, 3]}
        }],
        "meta": {
            "release": "r1797556484-e85ff0bde96f4bb4", "cataloguePatch": "ob51",
            "anotherNewField": true
        },
        "aNewTopLevelField": 1
    }"#;
    let server = server_answering_anything(body).await;

    let response = client_for(&server)
        .patches(PatchesOptions::default())
        .await
        .expect("patches should load");

    assert_eq!(response.release, RELEASE);
    assert_eq!(response.data.len(), 1);
    let patch = &response.data[0];
    assert_eq!(patch.id, "ob51");
    assert_eq!(patch.ends_at, None);
    assert!(patch.stats_window);
    assert!(!patch.recent_builds);
}

#[tokio::test]
async fn ranks_lists_the_whole_ladder_from_lowest_to_highest() {
    let server = server_with_ranks().await;
    let client = client_for(&server);

    let ranks = client
        .ranks(RanksOptions::default())
        .await
        .expect("ranks should load")
        .data;

    assert_eq!(ranks.len(), 27);
    let orders: Vec<u32> = ranks.iter().map(|rank| rank.order).collect();
    assert_eq!(orders, (1..=27).collect::<Vec<u32>>());

    // The lowest rank has no divisions and no stats.
    let clay = &ranks[0];
    assert_eq!(clay.id, "clay");
    assert_eq!(clay.name, "Clay");
    assert_eq!(clay.tier, "amber");
    assert_eq!(clay.division, None);
    assert_eq!(clay.min_sr, 0);
    assert_eq!(clay.max_sr, Some(199));
    assert_eq!(clay.top_players, None);
    assert_eq!(clay.stats_rank, None);
    assert_eq!(clay.description, None);

    let gold_2 = &ranks[11];
    assert_eq!(gold_2.id, "gold-2");
    assert_eq!(gold_2.name, "Gold 2");
    assert_eq!(gold_2.tier, "gold");
    assert_eq!(gold_2.division, Some(2));
    assert_eq!(gold_2.order, 12);
    assert_eq!(gold_2.min_sr, 2200);
    assert_eq!(gold_2.max_sr, Some(2399));
    assert_eq!(gold_2.stats_rank, None);
}

#[tokio::test]
async fn ranks_name_the_stats_floor_that_covers_them() {
    let server = server_with_ranks().await;
    let client = client_for(&server);

    let ranks = client
        .ranks(RanksOptions::default())
        .await
        .expect("ranks should load")
        .data;

    let floor_of = |id: &str| {
        let rank = ranks.iter().find(|rank| rank.id == id).expect("a rank");
        rank.stats_rank.clone()
    };
    // No stats below Obsidian.
    assert_eq!(floor_of("diamond-1"), None);
    assert_eq!(floor_of("obsidian-3"), Some(StatsRank::Obsidian));
    assert_eq!(floor_of("obsidian-1"), Some(StatsRank::Obsidian));
    assert_eq!(floor_of("master-3"), Some(StatsRank::Master));
    assert_eq!(floor_of("demigod"), Some(StatsRank::Demigod));
    assert_eq!(floor_of("deity"), Some(StatsRank::Demigod));
    assert_eq!(
        ranks
            .iter()
            .filter(|rank| rank.stats_rank.is_some())
            .count(),
        8
    );

    // A stats floor converts to the rank a stats request takes.
    assert_eq!(StatsRank::Obsidian.rank(), Some(Rank::Obsidian));
    assert_eq!(StatsRank::Master.rank(), Some(Rank::Master));
    assert_eq!(StatsRank::Demigod.rank(), Some(Rank::Demigod));
}

#[tokio::test]
async fn the_top_ranks_are_uncapped_and_deity_has_a_leaderboard_cap() {
    let server = server_with_ranks().await;
    let client = client_for(&server);

    let ranks = client
        .ranks(RanksOptions::default())
        .await
        .expect("ranks should load")
        .data;

    let demigod = &ranks[25];
    assert_eq!(demigod.id, "demigod");
    assert_eq!(demigod.tier, "demigod");
    assert_eq!(demigod.division, None);
    assert_eq!(demigod.min_sr, 5000);
    assert_eq!(demigod.max_sr, None);
    assert_eq!(demigod.top_players, None);
    assert_eq!(demigod.description, None);

    let deity = &ranks[26];
    assert_eq!(deity.id, "deity");
    assert_eq!(deity.name, "Deity");
    assert_eq!(deity.tier, "deity");
    assert_eq!(deity.division, None);
    assert_eq!(deity.order, 27);
    assert_eq!(deity.min_sr, 5500);
    assert_eq!(deity.max_sr, None);
    assert_eq!(deity.top_players, Some(100));
    assert_eq!(
        deity.description.as_deref(),
        Some(
            "Deity is the top 100 players at 5,500 SR or more. \
             Players outside the top 100 are Demigod."
        )
    );
}

#[tokio::test]
async fn ranks_response_carries_release_etag_and_cache_lifetime() {
    let server = server_with_ranks().await;
    let client = client_for(&server);

    let response = client
        .ranks(RanksOptions::default())
        .await
        .expect("ranks should load");

    assert_eq!(response.release, RELEASE);
    assert_eq!(response.etag.as_deref(), Some(RANKS_ETAG));
    assert_eq!(response.cache_lifetime, Some(Duration::from_secs(300)));
}

#[tokio::test]
async fn ranks_is_requested_from_v1_ranks_with_no_query_string() {
    let server = server_with_ranks().await;
    let client = client_for(&server);

    client
        .ranks(RanksOptions::default())
        .await
        .expect("ranks should load");

    assert_eq!(
        only_request(&server).await,
        ("/v1/ranks".to_owned(), None, None)
    );
}

#[tokio::test]
async fn ranks_resolves_an_sr_to_the_rank_that_contains_it() {
    let server = server_with_ranks_for_sr_4500().await;
    let client = client_for(&server);

    let response = client
        .ranks(RanksOptions::new().sr(4500))
        .await
        .expect("ranks should load");

    assert_eq!(
        only_request(&server).await,
        ("/v1/ranks".to_owned(), Some("sr=4500".to_owned()), None)
    );
    assert_eq!(response.release, RELEASE);
    assert_eq!(response.etag.as_deref(), Some(RANKS_SR_4500_ETAG));
    assert_eq!(response.cache_lifetime, Some(Duration::from_secs(300)));
    assert_eq!(response.data.len(), 1);
    let rank = &response.data[0];
    assert_eq!(rank.id, "master-3");
    assert_eq!(rank.name, "Master 3");
    assert_eq!(rank.tier, "master");
    assert_eq!(rank.division, Some(3));
    assert_eq!(rank.order, 23);
    assert_eq!(rank.min_sr, 4400);
    assert_eq!(rank.max_sr, Some(4599));
    assert_eq!(rank.top_players, None);
    assert_eq!(rank.stats_rank, Some(StatsRank::Master));
    assert_eq!(rank.description, None);
}

#[tokio::test]
async fn ranks_sends_every_option_with_its_documented_name() {
    let server = server_with_ranks_for_sr_4500().await;
    let client = client_for(&server);

    client
        .ranks(RanksOptions::new().release(RELEASE).sr(4500))
        .await
        .expect("ranks should load");

    assert_eq!(
        only_request(&server).await,
        (
            "/v1/ranks".to_owned(),
            Some(format!("release={RELEASE}&sr=4500")),
            None
        )
    );
}

#[tokio::test]
async fn ranks_sends_the_prior_etag_and_reports_not_modified() {
    let server = server_with_ranks().await;
    let client = client_for(&server);

    let outcome = client
        .ranks(RanksOptions::default())
        .if_none_match(RANKS_ETAG)
        .await
        .expect("a 304 is not an error");

    assert_eq!(
        only_request(&server).await,
        ("/v1/ranks".to_owned(), None, Some(RANKS_ETAG.to_owned()))
    );
    let Revalidated::NotModified(not_modified) = outcome else {
        panic!("expected not modified, got {outcome:?}");
    };
    assert_eq!(not_modified.etag.as_deref(), Some(RANKS_ETAG));
    assert_eq!(not_modified.cache_lifetime, Some(Duration::from_secs(300)));
}

#[tokio::test]
async fn ranks_with_a_stale_etag_returns_fresh_data_and_the_new_etag() {
    let server = server_with_ranks().await;
    let client = client_for(&server);

    let outcome = client
        .ranks(RanksOptions::default())
        .if_none_match(PATCHES_ETAG)
        .await
        .expect("ranks should load");

    let Revalidated::Fresh(response) = outcome else {
        panic!("expected fresh data, got {outcome:?}");
    };
    assert_eq!(response.etag.as_deref(), Some(RANKS_ETAG));
    assert_eq!(response.release, RELEASE);
    assert_eq!(response.data.len(), 27);
}

/// The body is a real `404` from the API, recorded for a stats request
/// pinned to a release that never existed; the API answers an unknown pin the
/// same way on every endpoint that takes one.
#[tokio::test]
async fn ranks_pinned_to_an_unknown_release_is_an_api_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/ranks"))
        .respond_with(
            ResponseTemplate::new(404).set_body_raw(UNKNOWN_RELEASE, "application/problem+json"),
        )
        .mount(&server)
        .await;

    let error = client_for(&server)
        .ranks(RanksOptions::new().release("r9999999999-0000000000000000"))
        .await
        .expect_err("a 404 is an error");

    let Error::Api(api) = error else {
        panic!("expected an API error, got {error:?}");
    };
    assert_eq!(api.status, 404);
    assert_eq!(api.code, ErrorCode::UnknownRelease);
}

/// Hand-written body, not a recording: the API documents that an SR at
/// Deity's floor or above matches both Demigod and Deity, and fields and
/// stats floors it might add later must not break decoding.
#[tokio::test]
async fn overlapping_ranks_unknown_fields_and_unknown_stats_floors_are_tolerated() {
    let body = r#"{
        "data": [
            {
                "id": "demigod", "name": "Demigod", "tier": "demigod", "division": null,
                "order": 26, "minSr": 5000, "maxSr": null, "topPlayers": null,
                "statsRank": "demigod"
            },
            {
                "id": "ascendant", "name": "Ascendant", "tier": "ascendant", "division": null,
                "order": 28, "minSr": 6000, "maxSr": null, "topPlayers": 10,
                "statsRank": "ascendant", "description": "The top 10 players.",
                "aFieldFromTheFuture": {"nested": [1, 2, 3]}
            }
        ],
        "meta": {
            "release": "r1797556484-e85ff0bde96f4bb4", "cataloguePatch": "ob50",
            "anotherNewField": true
        },
        "aNewTopLevelField": 1
    }"#;
    let server = server_answering_anything(body).await;

    let response = client_for(&server)
        .ranks(RanksOptions::new().sr(6000))
        .await
        .expect("ranks should load");

    assert_eq!(response.release, RELEASE);
    let ids: Vec<&str> = response.data.iter().map(|rank| rank.id.as_str()).collect();
    assert_eq!(ids, ["demigod", "ascendant"]);
    let ascendant: &LadderRank = &response.data[1];
    assert_eq!(ascendant.tier, "ascendant");
    assert_eq!(ascendant.top_players, Some(10));
    assert_eq!(
        ascendant.description.as_deref(),
        Some("The top 10 players.")
    );
    let unknown = StatsRank::Unknown("ascendant".to_owned());
    assert_eq!(ascendant.stats_rank, Some(unknown.clone()));
    assert_eq!(unknown.rank(), None);
}
