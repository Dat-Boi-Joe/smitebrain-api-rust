//! Recent builds, for one god and for every god, through the public client
//! against a local mock server.
//!
//! `recent-builds.god_18.rank-master` is a real, untrimmed
//! `GET /v1/recent-builds/god_18?rank=master` response recorded from release
//! `r1797556484-e85ff0bde96f4bb4`.
//!
//! `recent-builds.rank-master.trimmed` is a real
//! `GET /v1/recent-builds?rank=master` response from the same release,
//! trimmed because the full body is 12 MB: its `data` array was cut from 98
//! gods to 5, keeping their order and every build and field of each. The
//! five are the first god of the response (`god_83`, 178 builds), a god
//! whose builds hold equipment the god granted (`god_94`, 159 builds), the
//! god with the fewest builds (`god_63`, 73), a god with items past the six
//! main slots (`god_90`, 149) and the only god with builds whose aspect is
//! unknown (`god_17`, 240). `meta` is untouched, so it still counts the
//! 14,426 builds of all 98 gods and names every ID of the full response.
//!
//! The `ETag` and `Cache-Control` values are the ones the real API sent with
//! each body.
//!
//! To check the types against a full, untrimmed recording, point
//! `SMITEBRAIN_RECENT_BUILDS_SNAPSHOT` at one and run
//! `cargo test --test recent_builds -- --ignored --nocapture`.

use std::time::Duration;

use smitebrain_api::{
    BuildEquipment, BuildResult, BuildResultFilter, BuildSlot, BulkRecentBuildsOptions, Client,
    Error, ErrorCode, GodRecentBuildsOptions, ItemType, Rank, RecentBuild, RecentBuildsList,
    Revalidated, Role, RoleFilter, StatsWindow,
};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const GOD_BUILDS: &str =
    include_str!("fixtures/recent-builds.god_18.rank-master.r1797556484-e85ff0bde96f4bb4.json");
const BULK_BUILDS: &str =
    include_str!("fixtures/recent-builds.rank-master.trimmed.r1797556484-e85ff0bde96f4bb4.json");
const MANIFEST: &str = include_str!("fixtures/manifest.r1797556484-e85ff0bde96f4bb4.json");
/// The release the fixtures were recorded from.
const RELEASE: &str = "r1797556484-e85ff0bde96f4bb4";
/// The `ETag` headers the real API sent with each body, quotes included.
const GOD_BUILDS_ETAG: &str =
    "\"7dd8f02ca2e9542f9d5c3ebfcec437d2e483356d13d50c13e431108d6d7879bb\"";
/// The bulk response's `ETag` is a weak one.
const BULK_BUILDS_ETAG: &str =
    "W/\"a681f1f2efb22aefb34efa355b704c26669e063ecb26a0dd73b2350a3b086515\"";
/// The `Cache-Control` header the real API sent with the single-god body.
const CACHE_CONTROL: &str = "public, max-age=300";
/// The `Cache-Control` header the real API sent with the bulk body.
const BULK_CACHE_CONTROL: &str = "public, max-age=300, no-transform";

const GOD_BUILDS_PATH: &str = "/v1/recent-builds/god_18";
const BULK_BUILDS_PATH: &str = "/v1/recent-builds";

fn client_for(server: &MockServer) -> Client {
    Client::builder().base_url(server.uri()).build()
}

/// A server that answers every GET with `body`, whatever the path, so that
/// tests can assert on the path the client chose.
async fn server_with(etag: &str, cache_control: &str, body: &str) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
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

async fn server_with_god_builds() -> MockServer {
    server_with(GOD_BUILDS_ETAG, CACHE_CONTROL, GOD_BUILDS).await
}

async fn server_with_bulk_builds() -> MockServer {
    server_with(BULK_BUILDS_ETAG, BULK_CACHE_CONTROL, BULK_BUILDS).await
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

/// A server that answers every GET the way the API does before recent
/// builds are published: `503` with the `builds_pending` problem.
///
/// Hand-written: the body is the `builds_pending` example from the API's
/// OpenAPI document.
async fn server_answering_builds_pending() -> MockServer {
    let body = r#"{"title":"Recent builds are not ready","status":503,"code":"builds_pending","detail":"Recent builds haven't been published yet.","retryable":true,"type":"https://api.smitebrain.com/docs/errors.md#builds-pending"}"#;
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(
            ResponseTemplate::new(503)
                .insert_header("Cache-Control", "no-store")
                .insert_header("Retry-After", "60")
                .set_body_raw(body, "application/problem+json"),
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

/// The item IDs of a build's equipment, in the order the API listed them.
fn item_ids(build: &smitebrain_api::RecentBuild) -> Vec<Option<&str>> {
    build
        .equipment
        .iter()
        .map(|equipment| equipment.item.as_deref())
        .collect()
}

// ---------------------------------------------------------------------------
// One god: GET /v1/recent-builds/{god}
// ---------------------------------------------------------------------------

#[tokio::test]
async fn god_recent_builds_returns_the_gods_builds_newest_first() {
    let server = server_with_god_builds().await;
    let client = client_for(&server);

    let builds = client
        .god_recent_builds("god_18", Rank::Master, GodRecentBuildsOptions::default())
        .await
        .expect("recent builds should load")
        .data;

    assert_eq!(builds.god, "god_18");
    assert_eq!(builds.builds.len(), 152);
    let wins = builds
        .builds
        .iter()
        .filter(|build| build.result == BuildResult::Win)
        .count();
    assert_eq!(wins, 70);

    let newest = &builds.builds[0];
    assert_eq!(newest.played_on, "2026-12-17");
    assert_eq!(newest.patch.as_deref(), Some("ob50"));
    assert_eq!(newest.role, Role::Jungle);
    assert_eq!(newest.result, BuildResult::Loss);
    assert_eq!(newest.aspect, None);
    assert!(newest.aspect_known);
    assert_eq!(
        newest.opponents,
        ["god_5", "god_20", "god_46", "god_64", "god_83"]
    );

    let oldest = &builds.builds[151];
    assert_eq!(oldest.played_on, "2026-11-22");
    assert_eq!(oldest.patch.as_deref(), Some("ob48"));
    assert_eq!(oldest.role, Role::Carry);
}

#[tokio::test]
async fn god_recent_builds_list_each_builds_equipment_in_order() {
    let server = server_with_god_builds().await;
    let client = client_for(&server);

    let builds = client
        .god_recent_builds("god_18", Rank::Master, GodRecentBuildsOptions::default())
        .await
        .expect("recent builds should load")
        .data;

    // Starter, relic, the six main slots in position order, then the curio.
    let newest = &builds.builds[0];
    assert_eq!(
        item_ids(newest),
        [
            Some("item_161"),
            Some("item_46"),
            Some("item_170"),
            Some("item_14"),
            Some("item_110"),
            Some("item_59"),
            Some("item_139"),
            Some("item_231"),
            Some("item_221"),
        ]
    );
    let slots: Vec<&BuildSlot> = newest.equipment.iter().map(|e| &e.slot).collect();
    assert_eq!(
        slots,
        [
            &BuildSlot::Starter,
            &BuildSlot::Relic,
            &BuildSlot::Core,
            &BuildSlot::Core,
            &BuildSlot::Core,
            &BuildSlot::Core,
            &BuildSlot::Core,
            &BuildSlot::Core,
            &BuildSlot::Curio,
        ]
    );
    let positions: Vec<Option<u32>> = newest.equipment.iter().map(|e| e.position).collect();
    assert_eq!(
        positions,
        [
            None,
            None,
            Some(1),
            Some(2),
            Some(3),
            Some(4),
            Some(5),
            Some(6),
            Some(7)
        ]
    );
    let starter = &newest.equipment[0];
    assert_eq!(starter.kind, Some(ItemType::Starter));
    assert_eq!(starter.tier, None);
    assert!(!starter.derived);
    let shield = &newest.equipment[5];
    assert_eq!(shield.kind, Some(ItemType::Item));
    assert_eq!(shield.tier, Some(1));
    assert_eq!(newest.equipment[8].kind, Some(ItemType::Curio));

    // A build played with an aspect names it and lists it first.
    let with_aspect = &builds.builds[6];
    assert_eq!(with_aspect.aspect.as_deref(), Some("aspect_27"));
    assert!(with_aspect.aspect_known);
    let aspect = &with_aspect.equipment[0];
    assert_eq!(aspect.slot, BuildSlot::Aspect);
    assert_eq!(aspect.item.as_deref(), Some("aspect_27"));
    assert_eq!(aspect.kind, Some(ItemType::Aspect));
    assert_eq!(aspect.position, None);
    assert_eq!(with_aspect.equipment.len(), 10);

    let slots: usize = builds.builds.iter().map(|b| b.equipment.len()).sum();
    assert_eq!(slots, 1352);
}

#[tokio::test]
async fn god_recent_builds_describe_their_scope_counts_and_names() {
    let server = server_with_god_builds().await;
    let client = client_for(&server);

    let builds = client
        .god_recent_builds("god_18", Rank::Master, GodRecentBuildsOptions::default())
        .await
        .expect("recent builds should load")
        .data;

    assert_eq!(builds.computed_at.as_deref(), Some("2026-12-18T01:14:44Z"));
    let scope = builds.scope.expect("scope");
    assert_eq!(scope.rank.id, "master");
    assert_eq!(scope.rank.min_sr, 4400);
    assert_eq!(scope.role, None);
    assert_eq!(scope.role_requested, None);
    assert_eq!(scope.result, None);
    assert_eq!(scope.window.id, StatsWindow::Days30);
    assert_eq!(scope.window.patch, None);
    assert_eq!(scope.window.starts_at, "2026-11-19T00:00:00Z");
    assert_eq!(scope.window.ends_at, "2026-12-18T01:14:44Z");
    assert_eq!(scope.window.patches, ["ob48", "ob49", "ob50"]);
    // 50 builds are kept per role, so a god played in several roles has more.
    let count = builds.count.expect("count");
    assert_eq!(count.matched, 152);
    assert_eq!(count.returned, 152);
    assert_eq!(count.kept, 50);
    assert_eq!(builds.names.len(), 224);
    assert_eq!(builds.names["god_18"], "Achilles");
    assert_eq!(builds.names["item_161"], "Hunter's Cowl");
    assert_eq!(builds.names["aspect_27"], "Aspect of Prowess");
}

#[tokio::test]
async fn god_recent_builds_response_carries_release_etag_and_cache_lifetime() {
    let server = server_with_god_builds().await;
    let client = client_for(&server);

    let response = client
        .god_recent_builds("god_18", Rank::Master, GodRecentBuildsOptions::default())
        .await
        .expect("recent builds should load");

    assert_eq!(response.release, RELEASE);
    assert_eq!(response.etag.as_deref(), Some(GOD_BUILDS_ETAG));
    assert_eq!(response.cache_lifetime, Some(Duration::from_secs(300)));
}

#[tokio::test]
async fn god_recent_builds_with_default_options_sends_only_the_required_rank() {
    let server = server_with_god_builds().await;
    let client = client_for(&server);

    client
        .god_recent_builds("god_18", Rank::Master, GodRecentBuildsOptions::default())
        .await
        .expect("recent builds should load");

    let (path, query) = only_request(&server).await;
    assert_eq!(path, GOD_BUILDS_PATH);
    assert_eq!(query.as_deref(), Some("rank=master"));
}

#[tokio::test]
async fn god_recent_builds_sends_every_option_with_the_value_the_api_documents() {
    let server = server_with_god_builds().await;
    let client = client_for(&server);
    let options = GodRecentBuildsOptions::new()
        .role(Role::Jungle)
        .window(StatsWindow::Days14)
        .result(BuildResultFilter::Win)
        .limit(4)
        .release(RELEASE);

    client
        .god_recent_builds("god_18", Rank::Demigod, options)
        .await
        .expect("recent builds should load");

    let (path, query) = only_request(&server).await;
    assert_eq!(path, GOD_BUILDS_PATH);
    assert_eq!(
        query.as_deref(),
        Some(
            "rank=demigod&role=jungle&window=14d&result=win&limit=4\
             &release=r1797556484-e85ff0bde96f4bb4"
        )
    );
}

#[tokio::test]
async fn god_recent_builds_can_ask_for_losses_the_main_role_and_any_window() {
    let server = server_with_god_builds().await;
    let client = client_for(&server);

    let requests = [
        (
            GodRecentBuildsOptions::new()
                .role(RoleFilter::Main)
                .result(BuildResultFilter::Loss),
            "rank=obsidian&role=main&result=loss",
        ),
        (
            GodRecentBuildsOptions::new().window(StatsWindow::Days7),
            "rank=obsidian&window=7d",
        ),
        (
            GodRecentBuildsOptions::new().window(StatsWindow::Days30),
            "rank=obsidian&window=30d",
        ),
        (
            GodRecentBuildsOptions::new().window(StatsWindow::CurrentPatch),
            "rank=obsidian&window=current-patch",
        ),
        (
            GodRecentBuildsOptions::new().window(StatsWindow::PreviousPatch),
            "rank=obsidian&window=previous-patch",
        ),
        (
            GodRecentBuildsOptions::new().window(StatsWindow::Patch("ob49".to_owned())),
            "rank=obsidian&window=ob49",
        ),
    ];
    let mut expected = Vec::new();
    for (options, query) in requests {
        client
            .god_recent_builds("god_18", Rank::Obsidian, options)
            .await
            .expect("recent builds should load");
        expected.push(Some(query.to_owned()));
    }

    assert_eq!(all_queries(&server).await, expected);
}

#[tokio::test]
async fn god_recent_builds_puts_a_name_in_the_path_as_one_encoded_segment() {
    let server = server_with_god_builds().await;
    let client = client_for(&server);

    client
        .god_recent_builds(
            "Hua Mulan/?",
            Rank::Master,
            GodRecentBuildsOptions::default(),
        )
        .await
        .expect("recent builds should load");

    let (path, query) = only_request(&server).await;
    assert_eq!(path, "/v1/recent-builds/Hua%20Mulan%2F%3F");
    assert_eq!(query.as_deref(), Some("rank=master"));
}

#[tokio::test]
async fn god_recent_builds_sends_a_prior_etag_and_reports_not_modified() {
    let server =
        revalidating_server(GOD_BUILDS_PATH, GOD_BUILDS_ETAG, CACHE_CONTROL, GOD_BUILDS).await;
    let client = client_for(&server);

    let outcome = client
        .god_recent_builds("god_18", Rank::Master, GodRecentBuildsOptions::default())
        .if_none_match(GOD_BUILDS_ETAG)
        .await
        .expect("a 304 is not an error");

    let Revalidated::NotModified(not_modified) = outcome else {
        panic!("expected not modified, got {outcome:?}");
    };
    assert_eq!(not_modified.etag.as_deref(), Some(GOD_BUILDS_ETAG));
    assert_eq!(not_modified.cache_lifetime, Some(Duration::from_secs(300)));
    assert_eq!(
        only_if_none_match(&server).await.as_deref(),
        Some(GOD_BUILDS_ETAG)
    );
    let (path, query) = only_request(&server).await;
    assert_eq!(path, GOD_BUILDS_PATH);
    assert_eq!(query.as_deref(), Some("rank=master"));
}

#[tokio::test]
async fn god_recent_builds_with_a_stale_etag_returns_fresh_data() {
    let server =
        revalidating_server(GOD_BUILDS_PATH, GOD_BUILDS_ETAG, CACHE_CONTROL, GOD_BUILDS).await;
    let client = client_for(&server);

    let outcome = client
        .god_recent_builds("god_18", Rank::Master, GodRecentBuildsOptions::default())
        .if_none_match("\"stale\"")
        .await
        .expect("recent builds should load");

    let Revalidated::Fresh(response) = outcome else {
        panic!("expected fresh data, got {outcome:?}");
    };
    assert_eq!(response.data.god, "god_18");
    assert_eq!(response.data.builds.len(), 152);
    assert_eq!(response.etag.as_deref(), Some(GOD_BUILDS_ETAG));
    assert_eq!(
        only_if_none_match(&server).await.as_deref(),
        Some("\"stale\"")
    );
}

/// Hand-written body: the `builds_pending` example from the API's OpenAPI
/// document. The API only answers this before recent builds are published,
/// so it could not be recorded.
#[tokio::test]
async fn god_recent_builds_report_builds_pending_as_a_typed_api_error() {
    let server = server_answering_builds_pending().await;
    let client = client_for(&server);

    let error = client
        .god_recent_builds("god_18", Rank::Master, GodRecentBuildsOptions::default())
        .await
        .expect_err("a 503 should fail");

    let Error::Api(api) = error else {
        panic!("expected an API error, got {error:?}");
    };
    assert_eq!(api.status, 503);
    assert_eq!(api.code, ErrorCode::BuildsPending);
    assert_eq!(api.title, "Recent builds are not ready");
    assert!(api.retryable);
    assert_eq!(api.retry_after, Some(Duration::from_secs(60)));
}

/// Hand-written body, not a recording: fields and enum values the API might
/// add later must not break decoding. It also has the shapes the single-god
/// recording never shows: a `null` patch, an unknown aspect with its
/// unidentified equipment entry, an `"unknown"` slot, derived equipment, a
/// main-role request echoed in `meta.scope`, and a god without builds.
#[tokio::test]
async fn god_recent_builds_tolerate_unknown_fields_unknown_enum_values_and_nulls() {
    let body = r#"{
        "data": {
            "god": "god_1000",
            "builds": [
                {
                    "playedOn": "2027-01-02",
                    "patch": null,
                    "role": "roamer",
                    "result": "draw",
                    "aspect": null,
                    "aspectKnown": false,
                    "equipment": [
                        {"slot": "aspect", "position": null, "item": null, "type": null, "tier": null},
                        {"slot": "core", "position": 1, "item": "item_900", "type": "trinket", "tier": 0, "aFieldFromTheFuture": true},
                        {"slot": "core", "position": null, "item": "item_1", "type": "item", "tier": null, "derived": true},
                        {"slot": "mount", "position": 9, "item": "item_901", "type": "god-item", "tier": null},
                        {"slot": "unknown", "position": null, "item": null, "type": null, "tier": null}
                    ],
                    "opponents": [],
                    "aBuildFieldFromTheFuture": {"x": 1}
                },
                {
                    "playedOn": "2027-01-01",
                    "patch": "ob51",
                    "role": "mid",
                    "result": "win",
                    "aspect": null,
                    "aspectKnown": true,
                    "equipment": [],
                    "opponents": ["god_5"]
                }
            ],
            "aDataFieldFromTheFuture": 1
        },
        "meta": {
            "release": "r1797556484-e85ff0bde96f4bb4",
            "computedAt": "2027-01-02T01:00:00Z",
            "scope": {
                "rank": {"id": "grandmaster", "minSr": 5600, "label": "ignored"},
                "role": "mid",
                "roleRequested": "main",
                "window": {
                    "id": "current-patch",
                    "patch": "ob51",
                    "startsAt": "2026-12-29T11:30:00Z",
                    "endsAt": "2027-01-02T01:00:00Z",
                    "patches": ["ob51"],
                    "name": "ignored"
                },
                "result": "draw",
                "aScopeFieldFromTheFuture": null
            },
            "count": {"matched": 2, "returned": 2, "kept": 50, "dropped": 1},
            "names": {"god_1000": "Future"},
            "requested": {"input": "fut", "id": "god_1000", "name": "Future"},
            "notes": [{"code": "no_main_role", "message": "ignored"}],
            "aMetaFieldFromTheFuture": [1, 2, 3]
        },
        "aNewTopLevelField": "ignored"
    }"#;
    let server = server_with("\"hand-written\"", CACHE_CONTROL, body).await;
    let client = client_for(&server);

    let response = client
        .god_recent_builds("fut", Rank::Master, GodRecentBuildsOptions::default())
        .await
        .expect("recent builds should load");

    assert_eq!(response.release, RELEASE);
    let builds = response.data;
    assert_eq!(builds.god, "god_1000");
    assert_eq!(builds.builds.len(), 2);

    let build = &builds.builds[0];
    assert_eq!(build.patch, None);
    assert_eq!(build.role, Role::Unknown("roamer".to_owned()));
    assert_eq!(build.result, BuildResult::Unknown("draw".to_owned()));
    assert_eq!(build.aspect, None);
    assert!(!build.aspect_known);
    assert!(build.opponents.is_empty());
    let [aspect, trinket, derived, mount, unidentified] = build.equipment.as_slice() else {
        panic!("expected five equipment entries, got {:?}", build.equipment);
    };
    assert_eq!(aspect.slot, BuildSlot::Aspect);
    assert_eq!(aspect.item, None);
    assert_eq!(aspect.kind, None);
    assert_eq!(trinket.kind, Some(ItemType::Unknown("trinket".to_owned())));
    assert_eq!(trinket.tier, Some(0));
    assert!(!trinket.derived);
    assert!(derived.derived);
    assert_eq!(derived.position, None);
    assert_eq!(mount.slot, BuildSlot::Unknown("mount".to_owned()));
    assert_eq!(mount.position, Some(9));
    assert_eq!(mount.kind, Some(ItemType::GodItem));
    assert_eq!(unidentified.slot, BuildSlot::Unidentified);
    assert_eq!(unidentified.item, None);

    assert!(builds.builds[1].equipment.is_empty());
    assert_eq!(builds.builds[1].result, BuildResult::Win);

    let scope = builds.scope.expect("scope");
    assert_eq!(scope.rank.id, "grandmaster");
    assert_eq!(scope.rank.min_sr, 5600);
    assert_eq!(scope.role, Some(Role::Mid));
    assert_eq!(scope.role_requested, Some(RoleFilter::Main));
    assert_eq!(scope.window.patch.as_deref(), Some("ob51"));
    assert_eq!(scope.result, Some(BuildResult::Unknown("draw".to_owned())));
    assert_eq!(builds.count.expect("count").kept, 50);
}

/// Hand-written body, not a recording: a `meta` holding only the release
/// still decodes, and so does a god without builds.
#[tokio::test]
async fn god_recent_builds_decode_without_the_optional_meta_fields() {
    let body = r#"{"data": {"god": "god_1000", "builds": []},
        "meta": {"release": "r1797556484-e85ff0bde96f4bb4"}}"#;
    let server = server_with("\"hand-written\"", CACHE_CONTROL, body).await;
    let client = client_for(&server);

    let builds = client
        .god_recent_builds("god_1000", Rank::Master, GodRecentBuildsOptions::default())
        .await
        .expect("recent builds should load")
        .data;

    assert!(builds.builds.is_empty());
    assert_eq!(builds.computed_at, None);
    assert_eq!(builds.scope, None);
    assert_eq!(builds.count, None);
    assert!(builds.names.is_empty());
}

// ---------------------------------------------------------------------------
// Every god: GET /v1/recent-builds
// ---------------------------------------------------------------------------

#[tokio::test]
async fn bulk_recent_builds_return_the_builds_of_every_god_in_the_response() {
    let server = server_with_bulk_builds().await;
    let client = client_for(&server);

    let builds = client
        .bulk_recent_builds(Rank::Master, BulkRecentBuildsOptions::default())
        .await
        .expect("recent builds should load")
        .data;

    let per_god: Vec<(&str, usize)> = builds
        .gods
        .iter()
        .map(|god| (god.god.as_str(), god.builds.len()))
        .collect();
    assert_eq!(
        per_god,
        [
            ("god_83", 178),
            ("god_94", 159),
            ("god_63", 73),
            ("god_90", 149),
            ("god_17", 240),
        ]
    );
    let wins: Vec<usize> = builds
        .gods
        .iter()
        .map(|god| {
            god.builds
                .iter()
                .filter(|build| build.result == BuildResult::Win)
                .count()
        })
        .collect();
    assert_eq!(wins, [87, 77, 47, 81, 136]);
    let slots: Vec<usize> = builds
        .gods
        .iter()
        .map(|god| god.builds.iter().map(|b| b.equipment.len()).sum())
        .collect();
    assert_eq!(slots, [1616, 1412, 634, 1583, 2138]);
}

#[tokio::test]
async fn bulk_recent_builds_list_each_builds_equipment_in_order() {
    let server = server_with_bulk_builds().await;
    let client = client_for(&server);

    let builds = client
        .bulk_recent_builds(Rank::Master, BulkRecentBuildsOptions::default())
        .await
        .expect("recent builds should load")
        .data;

    // Sun Wukong's newest build: starter, relic, six main slots, curio.
    let build = &builds.gods[0].builds[0];
    assert_eq!(build.played_on, "2026-12-18");
    assert_eq!(build.patch.as_deref(), Some("ob50"));
    assert_eq!(build.role, Role::Solo);
    assert_eq!(build.result, BuildResult::Win);
    assert_eq!(build.aspect, None);
    assert!(build.aspect_known);
    assert_eq!(
        item_ids(build),
        [
            Some("item_153"),
            Some("item_101"),
            Some("item_226"),
            Some("item_110"),
            Some("item_209"),
            Some("item_137"),
            Some("item_180"),
            Some("item_59"),
            Some("item_221"),
        ]
    );
    assert_eq!(build.equipment[6].tier, Some(2));
    assert_eq!(
        build.opponents,
        ["god_23", "god_36", "god_62", "god_87", "god_95"]
    );

    // Aladdin's newest build: the lamp the god grants sits among the main
    // items, without a position, and is marked derived.
    let build = &builds.gods[1].builds[0];
    assert_eq!(
        item_ids(build),
        [
            Some("item_163"),
            Some("item_46"),
            Some("item_142"),
            Some("item_32"),
            Some("item_166"),
            Some("item_58"),
            Some("item_83"),
            Some("item_1"),
            Some("item_221"),
        ]
    );
    let lamp = &build.equipment[7];
    assert_eq!(lamp.slot, BuildSlot::Core);
    assert_eq!(lamp.position, None);
    assert_eq!(lamp.kind, Some(ItemType::Item));
    assert_eq!(lamp.tier, None);
    assert!(lamp.derived);
    assert!(!build.equipment[6].derived);

    // Vulcan's newest build: four main items, then two mods at positions 7
    // and 8, which pushes the curio to 9.
    let build = &builds.gods[3].builds[0];
    let positions: Vec<Option<u32>> = build.equipment.iter().map(|e| e.position).collect();
    assert_eq!(
        positions,
        [
            None,
            None,
            Some(1),
            Some(2),
            Some(3),
            Some(4),
            Some(7),
            Some(8),
            Some(9)
        ]
    );
    assert_eq!(build.equipment[6].item.as_deref(), Some("item_203"));
    assert_eq!(build.equipment[6].slot, BuildSlot::Core);
    assert_eq!(build.equipment[6].kind, Some(ItemType::GodItem));
    assert_eq!(build.equipment[8].slot, BuildSlot::Curio);

    // A build of The Morrigan whose aspect is unknown: the aspect slot was
    // reported, but not what was in it.
    let build = &builds.gods[4].builds[143];
    assert_eq!(build.played_on, "2026-12-10");
    assert_eq!(build.aspect, None);
    assert!(!build.aspect_known);
    let aspect = &build.equipment[0];
    assert_eq!(aspect.slot, BuildSlot::Aspect);
    assert_eq!(aspect.item, None);
    assert_eq!(aspect.kind, None);
    assert_eq!(aspect.tier, None);
    assert_eq!(build.equipment[1].item.as_deref(), Some("item_185"));
}

#[tokio::test]
async fn bulk_recent_builds_describe_their_scope_counts_and_names() {
    let server = server_with_bulk_builds().await;
    let client = client_for(&server);

    let builds = client
        .bulk_recent_builds(Rank::Master, BulkRecentBuildsOptions::default())
        .await
        .expect("recent builds should load")
        .data;

    assert_eq!(builds.computed_at.as_deref(), Some("2026-12-18T01:14:44Z"));
    let scope = builds.scope.expect("scope");
    assert_eq!(scope.rank.id, "master");
    assert_eq!(scope.rank.min_sr, 4400);
    assert_eq!(scope.role, None);
    assert_eq!(scope.role_requested, None);
    assert_eq!(scope.result, None);
    assert_eq!(scope.window.id, StatsWindow::Days30);
    assert_eq!(scope.window.patch, None);
    assert_eq!(scope.window.starts_at, "2026-11-19T00:00:00Z");
    assert_eq!(scope.window.ends_at, "2026-12-18T01:14:44Z");
    assert_eq!(scope.window.patches, ["ob48", "ob49", "ob50"]);
    // `meta` is the untrimmed one: it counts the builds of all 98 gods.
    let count = builds.count.expect("count");
    assert_eq!(count.matched, 14426);
    assert_eq!(count.returned, 14426);
    assert_eq!(count.kept, 50);
    assert_eq!(builds.names.len(), 422);
    assert_eq!(builds.names["god_83"], "Sun Wukong");
    assert_eq!(builds.names["item_226"], "Eye of Erebus");
}

#[tokio::test]
async fn bulk_recent_builds_response_carries_release_etag_and_cache_lifetime() {
    let server = server_with_bulk_builds().await;
    let client = client_for(&server);

    let response = client
        .bulk_recent_builds(Rank::Master, BulkRecentBuildsOptions::default())
        .await
        .expect("recent builds should load");

    assert_eq!(response.release, RELEASE);
    assert_eq!(response.etag.as_deref(), Some(BULK_BUILDS_ETAG));
    assert_eq!(response.cache_lifetime, Some(Duration::from_secs(300)));
}

#[tokio::test]
async fn bulk_recent_builds_with_default_options_sends_only_the_required_rank() {
    let server = server_with_bulk_builds().await;
    let client = client_for(&server);

    client
        .bulk_recent_builds(Rank::Master, BulkRecentBuildsOptions::default())
        .await
        .expect("recent builds should load");

    let (path, query) = only_request(&server).await;
    assert_eq!(path, BULK_BUILDS_PATH);
    assert_eq!(query.as_deref(), Some("rank=master"));
}

#[tokio::test]
async fn bulk_recent_builds_sends_every_option_with_the_value_the_api_documents() {
    let server = server_with_bulk_builds().await;
    let client = client_for(&server);
    let options = BulkRecentBuildsOptions::new()
        .role(Role::Support)
        .window(StatsWindow::PreviousPatch)
        .release(RELEASE);

    client
        .bulk_recent_builds(Rank::Obsidian, options)
        .await
        .expect("recent builds should load");

    let (path, query) = only_request(&server).await;
    assert_eq!(path, BULK_BUILDS_PATH);
    assert_eq!(
        query.as_deref(),
        Some(
            "rank=obsidian&role=support&window=previous-patch\
             &release=r1797556484-e85ff0bde96f4bb4"
        )
    );
}

/// The manifest lists one recent-builds URL per rank. The method makes that
/// request when given the rank and the manifest's release.
#[tokio::test]
async fn bulk_recent_builds_makes_the_request_the_manifest_lists_for_a_rank() {
    let server = server_with_bulk_builds().await;
    let client = client_for(&server);
    let manifest: serde_json::Value = serde_json::from_str(MANIFEST).expect("valid JSON");
    let listed = manifest["data"]["bulk"]["recentBuilds"]["demigod"]
        .as_str()
        .expect("the manifest lists a demigod URL");
    let listed = reqwest::Url::parse(listed).expect("a URL");

    client
        .bulk_recent_builds(
            Rank::Demigod,
            BulkRecentBuildsOptions::new().release(RELEASE),
        )
        .await
        .expect("recent builds should load");

    let requests = server.received_requests().await.expect("recording is on");
    let sent = &requests[0].url;
    assert_eq!(sent.path(), listed.path());
    let pairs = |url: &reqwest::Url| {
        let mut pairs: Vec<(String, String)> = url.query_pairs().into_owned().collect();
        pairs.sort();
        pairs
    };
    assert_eq!(pairs(sent), pairs(&listed));
}

#[tokio::test]
async fn bulk_recent_builds_sends_a_prior_etag_and_reports_not_modified() {
    let server = revalidating_server(
        BULK_BUILDS_PATH,
        BULK_BUILDS_ETAG,
        BULK_CACHE_CONTROL,
        BULK_BUILDS,
    )
    .await;
    let client = client_for(&server);

    let outcome = client
        .bulk_recent_builds(Rank::Master, BulkRecentBuildsOptions::default())
        .if_none_match(BULK_BUILDS_ETAG)
        .await
        .expect("a 304 is not an error");

    let Revalidated::NotModified(not_modified) = outcome else {
        panic!("expected not modified, got {outcome:?}");
    };
    assert_eq!(not_modified.etag.as_deref(), Some(BULK_BUILDS_ETAG));
    assert_eq!(not_modified.cache_lifetime, Some(Duration::from_secs(300)));
    assert_eq!(
        only_if_none_match(&server).await.as_deref(),
        Some(BULK_BUILDS_ETAG)
    );
    let (path, query) = only_request(&server).await;
    assert_eq!(path, BULK_BUILDS_PATH);
    assert_eq!(query.as_deref(), Some("rank=master"));
}

#[tokio::test]
async fn bulk_recent_builds_with_a_stale_etag_returns_fresh_data() {
    let server = revalidating_server(
        BULK_BUILDS_PATH,
        BULK_BUILDS_ETAG,
        BULK_CACHE_CONTROL,
        BULK_BUILDS,
    )
    .await;
    let client = client_for(&server);

    let outcome = client
        .bulk_recent_builds(Rank::Master, BulkRecentBuildsOptions::default())
        .if_none_match(GOD_BUILDS_ETAG)
        .await
        .expect("recent builds should load");

    let Revalidated::Fresh(response) = outcome else {
        panic!("expected fresh data, got {outcome:?}");
    };
    assert_eq!(response.data.gods.len(), 5);
    assert_eq!(response.etag.as_deref(), Some(BULK_BUILDS_ETAG));
    assert_eq!(
        only_if_none_match(&server).await.as_deref(),
        Some(GOD_BUILDS_ETAG)
    );
}

/// Hand-written body: the `builds_pending` example from the API's OpenAPI
/// document. The API only answers this before recent builds are published,
/// so it could not be recorded.
#[tokio::test]
async fn bulk_recent_builds_report_builds_pending_as_a_typed_api_error() {
    let server = server_answering_builds_pending().await;
    let client = client_for(&server);

    let error = client
        .bulk_recent_builds(Rank::Master, BulkRecentBuildsOptions::default())
        .await
        .expect_err("a 503 should fail");

    let Error::Api(api) = error else {
        panic!("expected an API error, got {error:?}");
    };
    assert_eq!(api.status, 503);
    assert_eq!(api.code, ErrorCode::BuildsPending);
    assert!(api.retryable);
}

/// Hand-written body, not a recording: fields and enum values the API might
/// add later must not break decoding, and neither does a god without builds.
#[tokio::test]
async fn bulk_recent_builds_tolerate_unknown_fields_unknown_enum_values_and_nulls() {
    let body = r#"{
        "data": [
            {
                "god": "god_1000",
                "builds": [
                    {
                        "playedOn": "2027-01-02",
                        "patch": null,
                        "role": "roamer",
                        "result": "draw",
                        "aspect": "aspect_900",
                        "aspectKnown": true,
                        "equipment": [
                            {"slot": "aspect", "position": null, "item": "aspect_900", "type": "aspect", "tier": null},
                            {"slot": "mount", "position": 12, "item": null, "type": "saddle", "tier": null, "derived": true, "new": 1}
                        ],
                        "opponents": ["god_1", "god_1001"],
                        "aBuildFieldFromTheFuture": 1
                    }
                ],
                "aGodFieldFromTheFuture": "ignored"
            },
            {"god": "god_1001", "builds": []}
        ],
        "meta": {
            "release": "r1797556484-e85ff0bde96f4bb4",
            "computedAt": "2027-01-02T01:00:00Z",
            "scope": {
                "rank": {"id": "master", "minSr": 4400},
                "role": "roamer",
                "window": {
                    "id": "ob51",
                    "patch": "ob51",
                    "startsAt": "2026-12-29T11:30:00Z",
                    "endsAt": "2027-01-02T01:00:00Z",
                    "patches": ["ob51"]
                }
            },
            "count": {"matched": 1, "returned": 1, "kept": 50},
            "names": {"god_1000": "Future"},
            "notes": [{"code": "small_sample", "message": "ignored"}],
            "aMetaFieldFromTheFuture": true
        },
        "aNewTopLevelField": "ignored"
    }"#;
    let server = server_with("\"hand-written\"", CACHE_CONTROL, body).await;
    let client = client_for(&server);

    let builds = client
        .bulk_recent_builds(Rank::Master, BulkRecentBuildsOptions::default())
        .await
        .expect("recent builds should load")
        .data;

    assert_eq!(builds.gods.len(), 2);
    let build = &builds.gods[0].builds[0];
    assert_eq!(build.patch, None);
    assert_eq!(build.role, Role::Unknown("roamer".to_owned()));
    assert_eq!(build.result, BuildResult::Unknown("draw".to_owned()));
    assert_eq!(build.aspect.as_deref(), Some("aspect_900"));
    let mount = &build.equipment[1];
    assert_eq!(mount.slot, BuildSlot::Unknown("mount".to_owned()));
    assert_eq!(mount.position, Some(12));
    assert_eq!(mount.item, None);
    assert_eq!(mount.kind, Some(ItemType::Unknown("saddle".to_owned())));
    assert!(mount.derived);
    assert!(builds.gods[1].builds.is_empty());
    let scope = builds.scope.expect("scope");
    assert_eq!(scope.role, Some(Role::Unknown("roamer".to_owned())));
    assert_eq!(scope.window.id, StatsWindow::Patch("ob51".to_owned()));
}

/// The response and options types are serializable, so a caller can keep
/// them: what was decoded from the recording survives a round trip.
#[tokio::test]
async fn recent_builds_types_round_trip_through_serde() {
    let server = server_with_bulk_builds().await;
    let client = client_for(&server);
    let builds = client
        .bulk_recent_builds(Rank::Master, BulkRecentBuildsOptions::default())
        .await
        .expect("recent builds should load")
        .data;

    let json = serde_json::to_string(&builds).expect("serializable");
    let restored: RecentBuildsList = serde_json::from_str(&json).expect("deserializable");
    assert_eq!(restored, builds.clone());
    // As in the API's own JSON, `derived` is written only when it is true.
    let lamp = serde_json::to_value(&builds.gods[1].builds[0].equipment[7]).expect("serializable");
    assert_eq!(lamp["derived"], true);
    let other = serde_json::to_value(&builds.gods[1].builds[0].equipment[6]).expect("serializable");
    assert!(other.get("derived").is_none());

    let options = GodRecentBuildsOptions::new()
        .role(RoleFilter::Main)
        .window(StatsWindow::Days7)
        .result(BuildResultFilter::Loss)
        .limit(3);
    let json = serde_json::to_string(&options).expect("serializable");
    assert_eq!(
        json,
        r#"{"role":"main","window":"7d","result":"loss","limit":3}"#
    );
    let restored: GodRecentBuildsOptions = serde_json::from_str(&json).expect("deserializable");
    assert_eq!(restored, options);
}

/// The types against a full, untrimmed recording of `GET /v1/recent-builds`,
/// which is too large to commit. Set `SMITEBRAIN_RECENT_BUILDS_SNAPSHOT` to
/// the path of one to run this; without it the test passes without checking
/// anything.
#[tokio::test]
#[ignore = "needs SMITEBRAIN_RECENT_BUILDS_SNAPSHOT to point at a full recording"]
async fn bulk_recent_builds_decode_a_full_recorded_response() {
    let Some(snapshot) = std::env::var_os("SMITEBRAIN_RECENT_BUILDS_SNAPSHOT") else {
        return;
    };
    let body = std::fs::read_to_string(&snapshot).expect("the snapshot should be readable");
    let server = server_with(BULK_BUILDS_ETAG, BULK_CACHE_CONTROL, &body).await;
    let client = client_for(&server);

    let builds = client
        .bulk_recent_builds(Rank::Master, BulkRecentBuildsOptions::default())
        .await
        .expect("the full recent builds should decode")
        .data;

    // No filter was sent, so every build the API counted must have decoded.
    let all: Vec<&RecentBuild> = builds.gods.iter().flat_map(|god| &god.builds).collect();
    let count = builds.count.expect("count");
    assert_eq!(all.len() as u64, count.returned);
    assert_eq!(count.matched, count.returned);
    assert!(builds.scope.is_some());
    assert!(!builds.gods.is_empty());
    for god in &builds.gods {
        assert!(
            builds.names.contains_key(&god.god),
            "{} has no name",
            god.god
        );
        assert!(
            !god.builds.is_empty(),
            "{} is listed without builds",
            god.god
        );
    }
    for build in &all {
        assert!(!build.equipment.is_empty());
        assert!(!matches!(build.role, Role::Unknown(_)), "{:?}", build.role);
        assert!(
            !matches!(build.result, BuildResult::Unknown(_)),
            "{:?}",
            build.result
        );
        if build.aspect.is_some() {
            assert!(build.aspect_known);
            assert_eq!(build.equipment[0].item, build.aspect);
        }
    }
    let equipment: Vec<&BuildEquipment> = all.iter().flat_map(|build| &build.equipment).collect();
    for entry in &equipment {
        assert!(!matches!(entry.slot, BuildSlot::Unknown(_)), "{entry:?}");
        assert!(
            !matches!(entry.kind, Some(ItemType::Unknown(_))),
            "{entry:?}"
        );
        if let Some(item) = &entry.item {
            assert!(builds.names.contains_key(item), "{item} has no name");
        }
    }
    // Totals, to compare with a count made straight from the JSON.
    let entries = |test: fn(&BuildEquipment) -> bool| -> usize {
        equipment.iter().filter(|entry| test(entry)).count()
    };
    println!(
        "decoded {} gods from {} bytes: {} builds ({} wins, {} with an aspect, {} with an \
         unknown aspect, {} without a patch), {} opponents, {} equipment entries ({} core, \
         {} aspect, {} without a position, {} without an item, {} without a type, \
         {} god items, {} untiered, {} derived), {} names",
        builds.gods.len(),
        body.len(),
        all.len(),
        all.iter()
            .filter(|build| build.result == BuildResult::Win)
            .count(),
        all.iter().filter(|build| build.aspect.is_some()).count(),
        all.iter().filter(|build| !build.aspect_known).count(),
        all.iter().filter(|build| build.patch.is_none()).count(),
        all.iter().map(|build| build.opponents.len()).sum::<usize>(),
        equipment.len(),
        entries(|entry| entry.slot == BuildSlot::Core),
        entries(|entry| entry.slot == BuildSlot::Aspect),
        entries(|entry| entry.position.is_none()),
        entries(|entry| entry.item.is_none()),
        entries(|entry| entry.kind.is_none()),
        entries(|entry| entry.kind == Some(ItemType::GodItem)),
        entries(|entry| entry.tier.is_none()),
        entries(|entry| entry.derived),
        builds.names.len(),
    );
}
