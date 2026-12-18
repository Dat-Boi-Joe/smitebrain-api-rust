//! Item stats by slot and one item's stats through the public client
//! against a local mock server.
//!
//! The three fixtures are real, untrimmed responses recorded from release
//! `r1797556484-e85ff0bde96f4bb4`:
//!
//! - `stats-items.rank-master`: `GET /v1/stats/items?rank=master`
//! - `stats-item.item_2.rank-master`: `GET /v1/stats/items/item_2?rank=master`
//! - `stats-item.aspect_54.rank-master`:
//!   `GET /v1/stats/items/aspect_54?rank=master`
//!
//! The `ETag` and `Cache-Control` values are the ones the real API sent with
//! each body.

use std::time::Duration;

use smitebrain_api::{
    Client, Error, ErrorCode, ItemSlot, ItemSlotFilter, ItemStatsDetailOptions, ItemStatsKind,
    ItemStatsOptions, ItemStatsSort, ItemType, Rank, Revalidated, Role, StatsWindow,
};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const ITEM_STATS: &str =
    include_str!("fixtures/stats-items.rank-master.r1797556484-e85ff0bde96f4bb4.json");
const ITEM_DETAIL: &str =
    include_str!("fixtures/stats-item.item_2.rank-master.r1797556484-e85ff0bde96f4bb4.json");
const ASPECT_DETAIL: &str =
    include_str!("fixtures/stats-item.aspect_54.rank-master.r1797556484-e85ff0bde96f4bb4.json");
/// The release the fixtures were recorded from.
const RELEASE: &str = "r1797556484-e85ff0bde96f4bb4";
/// The `ETag` headers the real API sent with each body, quotes included.
const ITEM_STATS_ETAG: &str =
    "\"4849b2b13ca33c7e58f2c6561f0b051ad13143a0afbaf3fb024b5833053480b7\"";
const ITEM_DETAIL_ETAG: &str =
    "\"a917b58a56f68d7eb7eff05dd1063634091f02cd8fb602f7912872df8f713bf2\"";
const ASPECT_DETAIL_ETAG: &str =
    "\"2674e6c20ba35fd068f3acc76df905fe6109c6bcf3bbeae2a62f9f8d2dad7f55\"";
/// The `Cache-Control` header the real API sent with every body.
const CACHE_CONTROL: &str = "public, max-age=300";

const ITEM_STATS_PATH: &str = "/v1/stats/items";
const ITEM_DETAIL_PATH: &str = "/v1/stats/items/item_2";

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

async fn server_with_item_stats() -> MockServer {
    server_with(ITEM_STATS_ETAG, ITEM_STATS).await
}

async fn server_with_item_detail() -> MockServer {
    server_with(ITEM_DETAIL_ETAG, ITEM_DETAIL).await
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
// Items by slot: GET /v1/stats/items
// ---------------------------------------------------------------------------

#[tokio::test]
async fn item_stats_lists_items_of_every_slot() {
    let server = server_with_item_stats().await;
    let client = client_for(&server);

    let items = client
        .item_stats(Rank::Master, ItemStatsOptions::default())
        .await
        .expect("item stats should load")
        .data
        .items;

    assert_eq!(items.len(), 164);
    let in_slot = |slot: ItemSlot| items.iter().filter(|item| item.slot == slot).count();
    assert_eq!(in_slot(ItemSlot::Core), 143);
    assert_eq!(in_slot(ItemSlot::Starter), 12);
    assert_eq!(in_slot(ItemSlot::Relic), 6);
    assert_eq!(in_slot(ItemSlot::Curio), 3);

    let curio = &items[0];
    assert_eq!(curio.item, "item_221");
    assert_eq!(curio.games, 11280);
    assert_eq!(curio.wins, 5826);
    assert_eq!(curio.win_rate, Some(0.5165));
    assert_eq!(curio.win_rate_lower_bound, Some(0.5073));
    assert_eq!(curio.win_rate_upper_bound, Some(0.5257));
    assert_eq!(curio.use_rate, Some(0.8207));
    assert_eq!(curio.kind, ItemType::Curio);
    assert_eq!(curio.tier, None);
    assert_eq!(curio.slot, ItemSlot::Curio);
    assert_eq!(curio.upgrades_to, None);
    assert_eq!(curio.upgraded_games, None);
    assert_eq!(curio.excerpt, None);

    let relic = &items[1];
    assert_eq!(relic.item, "item_46");
    assert_eq!(relic.kind, ItemType::Relic);
    assert_eq!(relic.tier, Some(3));
    assert_eq!(relic.slot, ItemSlot::Relic);
    assert_eq!(relic.use_rate, Some(0.3932));

    let core = &items[3];
    assert_eq!(core.item, "item_209");
    assert_eq!(core.games, 3024);
    assert_eq!(core.wins, 1667);
    assert_eq!(core.win_rate, Some(0.5513));
    assert_eq!(core.use_rate, Some(0.22));
    assert_eq!(core.kind, ItemType::Item);
    assert_eq!(core.tier, Some(3));
    assert_eq!(core.slot, ItemSlot::Core);

    let last = &items[163];
    assert_eq!(last.item, "item_172");
    assert_eq!(last.games, 2);
    assert_eq!(last.wins, 0);
    assert_eq!(last.win_rate, Some(0.0));
    assert_eq!(last.win_rate_upper_bound, Some(0.6576));
    assert_eq!(last.use_rate, Some(0.0001));
}

#[tokio::test]
async fn item_stats_starter_rows_carry_the_upgrade_they_share_a_row_with() {
    let server = server_with_item_stats().await;
    let client = client_for(&server);

    let items = client
        .item_stats(Rank::Master, ItemStatsOptions::default())
        .await
        .expect("item stats should load")
        .data
        .items;

    let starter = &items[5];
    assert_eq!(starter.item, "item_153");
    assert_eq!(starter.games, 2694);
    assert_eq!(starter.wins, 1382);
    assert_eq!(starter.win_rate, Some(0.513));
    assert_eq!(starter.win_rate_lower_bound, Some(0.4941));
    assert_eq!(starter.win_rate_upper_bound, Some(0.5318));
    assert_eq!(starter.use_rate, Some(0.196));
    assert_eq!(starter.kind, ItemType::Starter);
    assert_eq!(starter.tier, None);
    assert_eq!(starter.slot, ItemSlot::Starter);
    assert_eq!(starter.upgrades_to.as_deref(), Some("item_163"));
    assert_eq!(starter.upgraded_games, Some(1566));
}

#[tokio::test]
async fn item_stats_describe_the_cohort_and_count_the_rows() {
    let server = server_with_item_stats().await;
    let client = client_for(&server);

    let stats = client
        .item_stats(Rank::Master, ItemStatsOptions::default())
        .await
        .expect("item stats should load")
        .data;

    assert_eq!(stats.computed_at.as_deref(), Some("2026-12-18T01:14:44Z"));

    let sample = stats.sample.expect("sample");
    assert_eq!(sample.matches, 2318);
    assert_eq!(sample.games, 13744);
    assert_eq!(sample.wins, 7147);
    assert_eq!(sample.win_rate, Some(0.52));
    assert_eq!(sample.players_per_match, 5.954);

    let count = stats.count.expect("count");
    assert_eq!((count.matched, count.returned), (164, 164));

    assert_eq!(stats.names.len(), 176);
    assert_eq!(stats.names["item_221"], "Bifrost Shard");
    assert_eq!(stats.names["item_163"], "Bluestone Brooch");
}

#[tokio::test]
async fn item_stats_response_carries_release_etag_and_cache_lifetime() {
    let server = server_with_item_stats().await;
    let client = client_for(&server);

    let response = client
        .item_stats(Rank::Master, ItemStatsOptions::default())
        .await
        .expect("item stats should load");

    assert_eq!(response.release, RELEASE);
    assert_eq!(response.etag.as_deref(), Some(ITEM_STATS_ETAG));
    assert_eq!(response.cache_lifetime, Some(Duration::from_secs(300)));
}

#[tokio::test]
async fn item_stats_with_default_options_sends_only_the_required_rank() {
    let server = server_with_item_stats().await;
    let client = client_for(&server);

    client
        .item_stats(Rank::Master, ItemStatsOptions::default())
        .await
        .expect("item stats should load");

    let (path, query) = only_request(&server).await;
    assert_eq!(path, ITEM_STATS_PATH);
    assert_eq!(query.as_deref(), Some("rank=master"));
}

#[tokio::test]
async fn item_stats_sends_every_option_with_the_value_the_api_documents() {
    let server = server_with_item_stats().await;
    let client = client_for(&server);
    let options = ItemStatsOptions::new()
        .role(Role::Jungle)
        .window(StatsWindow::Days30)
        .sort(ItemStatsSort::WinRateLowerBound)
        .slot(ItemSlotFilter::Core)
        .effect("anti heal")
        .min_games(50)
        .limit(25)
        .include_components(true)
        .release(RELEASE);

    client
        .item_stats(Rank::Demigod, options)
        .await
        .expect("item stats should load");

    let (path, query) = only_request(&server).await;
    assert_eq!(path, ITEM_STATS_PATH);
    assert_eq!(
        query.as_deref(),
        Some(
            "rank=demigod&role=jungle&window=30d&sort=winRateLowerBound&slot=core\
             &effect=anti+heal&minGames=50&limit=25&includeComponents=true\
             &release=r1797556484-e85ff0bde96f4bb4"
        )
    );
    // The space in the effect arrives as a space once the query is decoded.
    let requests = server.received_requests().await.expect("recording is on");
    let effect = requests[0]
        .url
        .query_pairs()
        .find(|(name, _)| name == "effect")
        .map(|(_, value)| value.into_owned());
    assert_eq!(effect.as_deref(), Some("anti heal"));
}

#[tokio::test]
async fn item_stats_sends_each_sort_slot_and_scope_as_the_api_spells_it() {
    let server = server_with_item_stats().await;
    let client = client_for(&server);
    let options = ItemStatsOptions::new;
    let requests_to_make = [
        (
            Rank::Obsidian,
            options().sort(ItemStatsSort::UseRate),
            "rank=obsidian&sort=useRate",
        ),
        (
            Rank::Master,
            options().sort(ItemStatsSort::WinRate),
            "rank=master&sort=winRate",
        ),
        (
            Rank::Master,
            options().sort(ItemStatsSort::Games),
            "rank=master&sort=games",
        ),
        (
            Rank::Master,
            options().slot(ItemSlotFilter::Starter),
            "rank=master&slot=starter",
        ),
        (
            Rank::Master,
            options().slot(ItemSlotFilter::Relic),
            "rank=master&slot=relic",
        ),
        (
            Rank::Master,
            options().slot(ItemSlotFilter::Curio),
            "rank=master&slot=curio",
        ),
        (
            Rank::Master,
            options().slot(ItemSlotFilter::Unrecorded),
            "rank=master&slot=unknown",
        ),
        (
            Rank::Master,
            options().role(Role::Carry),
            "rank=master&role=carry",
        ),
        (
            Rank::Master,
            options().window(StatsWindow::Patch("ob49".to_owned())),
            "rank=master&window=ob49",
        ),
        (
            Rank::Master,
            options().window(StatsWindow::PreviousPatch),
            "rank=master&window=previous-patch",
        ),
        (
            Rank::Master,
            options().effect("cdr"),
            "rank=master&effect=cdr",
        ),
        (
            Rank::Master,
            options().include_components(false),
            "rank=master&includeComponents=false",
        ),
    ];

    for (rank, options, _) in &requests_to_make {
        client
            .item_stats(*rank, options.clone())
            .await
            .expect("item stats should load");
    }

    let expected: Vec<Option<String>> = requests_to_make
        .iter()
        .map(|(_, _, query)| Some((*query).to_owned()))
        .collect();
    assert_eq!(all_queries(&server).await, expected);
}

#[tokio::test]
async fn item_stats_sends_a_prior_etag_and_reports_not_modified() {
    let server = revalidating_server(ITEM_STATS_PATH, ITEM_STATS_ETAG, ITEM_STATS).await;
    let client = client_for(&server);

    let outcome = client
        .item_stats(Rank::Master, ItemStatsOptions::default())
        .if_none_match(ITEM_STATS_ETAG)
        .await
        .expect("a 304 is not an error");

    let Revalidated::NotModified(not_modified) = outcome else {
        panic!("expected not modified, got {outcome:?}");
    };
    assert_eq!(not_modified.etag.as_deref(), Some(ITEM_STATS_ETAG));
    assert_eq!(not_modified.cache_lifetime, Some(Duration::from_secs(300)));
    assert_eq!(
        only_if_none_match(&server).await.as_deref(),
        Some(ITEM_STATS_ETAG)
    );
    let (path, query) = only_request(&server).await;
    assert_eq!(path, ITEM_STATS_PATH);
    assert_eq!(query.as_deref(), Some("rank=master"));
}

#[tokio::test]
async fn item_stats_with_a_stale_etag_returns_fresh_data() {
    let server = revalidating_server(ITEM_STATS_PATH, ITEM_STATS_ETAG, ITEM_STATS).await;
    let client = client_for(&server);

    let outcome = client
        .item_stats(Rank::Master, ItemStatsOptions::default())
        .if_none_match("\"an-older-etag\"")
        .await
        .expect("item stats should load");

    let Revalidated::Fresh(response) = outcome else {
        panic!("expected fresh data, got {outcome:?}");
    };
    assert_eq!(response.data.items.len(), 164);
    assert_eq!(response.etag.as_deref(), Some(ITEM_STATS_ETAG));
    assert_eq!(
        only_if_none_match(&server).await.as_deref(),
        Some("\"an-older-etag\"")
    );
}

/// Hand-written body, not a recording: fields and enum values the API might
/// add later must not break decoding. It also has what the recording lacks:
/// the `excerpt` an effect filter adds, the `unknown` slot, a starter
/// without an upgrade, null rates, and a `meta` with only the release.
#[tokio::test]
async fn item_stats_tolerate_unknown_fields_unknown_enum_values_and_nulls() {
    let body = r#"{
        "data": [
            {
                "item": "item_1000", "games": 0, "wins": 0, "winRate": null,
                "winRateLowerBound": null, "winRateUpperBound": null, "useRate": null,
                "type": "trinket", "tier": null, "slot": "trinket-slot",
                "aRowFieldFromTheFuture": {"x": 1}
            },
            {
                "item": "item_1001", "games": 12, "wins": 7, "winRate": 0.5833,
                "winRateLowerBound": 0.3195, "winRateUpperBound": 0.8067, "useRate": 0.001,
                "type": "god-item", "tier": 0, "slot": "unknown",
                "excerpt": "Enemies hit have their healing reduced by 40%"
            },
            {
                "item": "item_1002", "games": 5, "wins": 2, "winRate": 0.4,
                "winRateLowerBound": 0.1176, "winRateUpperBound": 0.7693, "useRate": 0.0004,
                "type": "starter", "tier": null, "slot": "starter",
                "upgradesTo": null, "upgradedGames": 0
            }
        ],
        "meta": {
            "release": "r1-test",
            "aMetaFieldFromTheFuture": true
        }
    }"#;
    let server = server_with("\"hand-written\"", body).await;
    let client = client_for(&server);

    let response = client
        .item_stats(Rank::Master, ItemStatsOptions::default())
        .await
        .expect("an unknown field or enum value must not fail decoding");

    assert_eq!(response.release, "r1-test");
    let stats = response.data;
    assert_eq!(stats.computed_at, None);
    assert_eq!(stats.sample, None);
    assert_eq!(stats.count, None);
    assert!(stats.names.is_empty());

    let unknown = &stats.items[0];
    assert_eq!(unknown.kind, ItemType::Unknown("trinket".to_owned()));
    assert_eq!(unknown.slot, ItemSlot::Unknown("trinket-slot".to_owned()));
    assert_eq!(unknown.slot.as_str(), "trinket-slot");
    assert_eq!(unknown.games, 0);
    assert_eq!(unknown.win_rate, None);
    assert_eq!(unknown.win_rate_lower_bound, None);
    assert_eq!(unknown.win_rate_upper_bound, None);
    assert_eq!(unknown.use_rate, None);
    assert_eq!(unknown.tier, None);

    let unrecorded = &stats.items[1];
    assert_eq!(unrecorded.kind, ItemType::GodItem);
    assert_eq!(unrecorded.slot, ItemSlot::Unrecorded);
    assert_eq!(unrecorded.tier, Some(0));
    assert_eq!(
        unrecorded.excerpt.as_deref(),
        Some("Enemies hit have their healing reduced by 40%")
    );

    let starter = &stats.items[2];
    assert_eq!(starter.slot, ItemSlot::Starter);
    assert_eq!(starter.upgrades_to, None);
    assert_eq!(starter.upgraded_games, Some(0));
}

// ---------------------------------------------------------------------------
// One item: GET /v1/stats/items/{item}
// ---------------------------------------------------------------------------

#[tokio::test]
async fn item_stats_detail_ranks_the_item_in_each_slot_it_is_held_in() {
    let server = server_with_item_detail().await;
    let client = client_for(&server);

    let item = client
        .item_stats_detail("item_2", Rank::Master, ItemStatsDetailOptions::default())
        .await
        .expect("item detail should load")
        .data
        .item;

    assert_eq!(item.item, "item_2");
    assert_eq!(item.kind, ItemStatsKind::Item);
    assert_eq!(
        item.summary.as_deref(),
        Some("Gain Strength when below half health")
    );
    assert_eq!(item.requested, None);
    assert!(item.aspects.is_empty());

    assert_eq!(item.slots.len(), 1);
    let slot = &item.slots[0];
    assert_eq!(slot.stats.item, "item_2");
    assert_eq!(slot.stats.games, 30);
    assert_eq!(slot.stats.wins, 11);
    assert_eq!(slot.stats.win_rate, Some(0.3667));
    assert_eq!(slot.stats.win_rate_lower_bound, Some(0.2187));
    assert_eq!(slot.stats.win_rate_upper_bound, Some(0.5449));
    assert_eq!(slot.stats.use_rate, Some(0.0022));
    assert_eq!(slot.stats.kind, ItemType::Item);
    assert_eq!(slot.stats.tier, Some(2));
    assert_eq!(slot.stats.slot, ItemSlot::Core);
    assert_eq!(slot.stats.upgrades_to, None);
    assert_eq!(slot.stats.upgraded_games, None);
    assert_eq!(slot.slot_rank, 170);
    assert_eq!(slot.slot_items, 197);
}

#[tokio::test]
async fn item_stats_detail_lists_the_gods_that_hold_the_item_most() {
    let server = server_with_item_detail().await;
    let client = client_for(&server);

    let item = client
        .item_stats_detail("item_2", Rank::Master, ItemStatsDetailOptions::default())
        .await
        .expect("item detail should load")
        .data
        .item;

    let gods = item.gods.expect("the top gods are published");
    assert_eq!(gods.len(), 10);
    assert_eq!(gods[0].god, "god_5");
    assert_eq!(gods[0].games, 3);
    assert_eq!(gods[0].wins, 1);
    assert_eq!(gods[0].win_rate, Some(0.3333));
    assert_eq!(gods[0].use_rate, Some(0.0118));
    assert_eq!(gods[1].god, "god_89");
    assert_eq!(gods[1].wins, 0);
    assert_eq!(gods[1].win_rate, Some(0.0));
    assert_eq!(gods[9].god, "god_22");
    assert_eq!(gods[9].games, 1);
    assert_eq!(gods[9].win_rate, Some(1.0));
    assert_eq!(gods[9].use_rate, Some(0.0042));
}

#[tokio::test]
async fn item_stats_detail_describes_its_cohort_and_names_its_ids() {
    let server = server_with_item_detail().await;
    let client = client_for(&server);

    let detail = client
        .item_stats_detail("item_2", Rank::Master, ItemStatsDetailOptions::default())
        .await
        .expect("item detail should load")
        .data;

    assert_eq!(detail.computed_at.as_deref(), Some("2026-12-18T01:14:44Z"));
    let sample = detail.sample.expect("sample");
    assert_eq!(sample.matches, 2318);
    assert_eq!(sample.games, 13744);
    assert_eq!(sample.wins, 7147);
    assert_eq!(sample.win_rate, Some(0.52));
    assert_eq!(sample.players_per_match, 5.954);
    assert_eq!(detail.names.len(), 11);
    assert_eq!(detail.names["item_2"], "Adamantine Sickle");
    assert_eq!(detail.names["god_5"], "Loki");
    assert_eq!(detail.requested, None);
}

#[tokio::test]
async fn item_stats_detail_of_an_aspect_compares_it_with_no_aspect_games() {
    let server = server_with(ASPECT_DETAIL_ETAG, ASPECT_DETAIL).await;
    let client = client_for(&server);

    let response = client
        .item_stats_detail("aspect_54", Rank::Master, ItemStatsDetailOptions::default())
        .await
        .expect("aspect detail should load");

    assert_eq!(response.release, RELEASE);
    assert_eq!(response.etag.as_deref(), Some(ASPECT_DETAIL_ETAG));
    let (path, query) = only_request(&server).await;
    assert_eq!(path, "/v1/stats/items/aspect_54");
    assert_eq!(query.as_deref(), Some("rank=master"));

    let detail = response.data;
    assert_eq!(detail.names["aspect_54"], "Aspect of the Denmother");
    assert_eq!(detail.names["god_25"], "Artio");
    let item = detail.item;
    assert_eq!(item.item, "aspect_54");
    assert_eq!(item.kind, ItemStatsKind::Aspect);
    assert_eq!(item.summary, None);
    assert!(item.slots.is_empty());

    assert_eq!(item.aspects.len(), 1);
    let aspect = &item.aspects[0];
    assert_eq!(aspect.aspect, "aspect_54");
    assert_eq!(aspect.god, "god_25");
    assert_eq!(aspect.games, 119);
    assert_eq!(aspect.wins, 72);
    assert_eq!(aspect.win_rate, Some(0.605));
    assert_eq!(aspect.win_rate_lower_bound, Some(0.5152));
    assert_eq!(aspect.win_rate_upper_bound, Some(0.6883));
    assert_eq!(aspect.use_rate, Some(0.7083));
    assert_eq!(aspect.without_aspect.games, 49);
    assert_eq!(aspect.without_aspect.wins, 27);
    assert_eq!(aspect.without_aspect.win_rate, Some(0.551));
    assert_eq!(aspect.without_aspect.win_rate_lower_bound, Some(0.4131));
    assert_eq!(aspect.without_aspect.win_rate_upper_bound, Some(0.6815));
    assert_eq!(aspect.delta, Some(0.054));

    let gods = item.gods.expect("the top gods are published");
    assert_eq!(gods.len(), 1);
    assert_eq!(gods[0].god, "god_25");
    assert_eq!(gods[0].games, 119);
    assert_eq!(gods[0].use_rate, Some(0.7083));
}

#[tokio::test]
async fn item_stats_detail_response_carries_release_etag_and_cache_lifetime() {
    let server = server_with_item_detail().await;
    let client = client_for(&server);

    let response = client
        .item_stats_detail("item_2", Rank::Master, ItemStatsDetailOptions::default())
        .await
        .expect("item detail should load");

    assert_eq!(response.release, RELEASE);
    assert_eq!(response.etag.as_deref(), Some(ITEM_DETAIL_ETAG));
    assert_eq!(response.cache_lifetime, Some(Duration::from_secs(300)));
}

#[tokio::test]
async fn item_stats_detail_with_default_options_sends_only_the_required_rank() {
    let server = server_with_item_detail().await;
    let client = client_for(&server);

    client
        .item_stats_detail("item_2", Rank::Master, ItemStatsDetailOptions::default())
        .await
        .expect("item detail should load");

    let (path, query) = only_request(&server).await;
    assert_eq!(path, ITEM_DETAIL_PATH);
    assert_eq!(query.as_deref(), Some("rank=master"));
}

#[tokio::test]
async fn item_stats_detail_sends_every_option_with_the_value_the_api_documents() {
    let server = server_with_item_detail().await;
    let client = client_for(&server);
    let options = ItemStatsDetailOptions::new()
        .role(Role::Jungle)
        .window(StatsWindow::Days30)
        .release(RELEASE);

    client
        .item_stats_detail("item_2", Rank::Demigod, options)
        .await
        .expect("item detail should load");

    let (path, query) = only_request(&server).await;
    assert_eq!(path, ITEM_DETAIL_PATH);
    assert_eq!(
        query.as_deref(),
        Some("rank=demigod&role=jungle&window=30d&release=r1797556484-e85ff0bde96f4bb4")
    );
}

#[tokio::test]
async fn item_stats_detail_sends_each_option_on_its_own() {
    let server = server_with_item_detail().await;
    let client = client_for(&server);
    let options = ItemStatsDetailOptions::new;
    let requests_to_make = [
        (
            Rank::Obsidian,
            options().role(Role::Support),
            "rank=obsidian&role=support",
        ),
        (
            Rank::Master,
            options().window(StatsWindow::Days7),
            "rank=master&window=7d",
        ),
        (
            Rank::Master,
            options().window(StatsWindow::Patch("ob49".to_owned())),
            "rank=master&window=ob49",
        ),
        (
            Rank::Master,
            options().release("r1-test"),
            "rank=master&release=r1-test",
        ),
    ];

    for (rank, options, _) in &requests_to_make {
        client
            .item_stats_detail("item_2", *rank, options.clone())
            .await
            .expect("item detail should load");
    }

    let expected: Vec<Option<String>> = requests_to_make
        .iter()
        .map(|(_, _, query)| Some((*query).to_owned()))
        .collect();
    assert_eq!(all_queries(&server).await, expected);
}

#[tokio::test]
async fn item_stats_detail_puts_a_name_in_the_path_as_one_encoded_segment() {
    let server = server_with_item_detail().await;
    let client = client_for(&server);
    let items = [
        ("Bloodforge", "/v1/stats/items/Bloodforge"),
        ("Bumba's Hammer", "/v1/stats/items/Bumba%27s%20Hammer"),
        ("adamantine-sickle", "/v1/stats/items/adamantine-sickle"),
        ("aspect_54", "/v1/stats/items/aspect_54"),
        ("a/b?c#d", "/v1/stats/items/a%2Fb%3Fc%23d"),
    ];

    for (item, _) in items {
        client
            .item_stats_detail(item, Rank::Master, ItemStatsDetailOptions::default())
            .await
            .expect("item detail should load");
    }

    let requests = server.received_requests().await.expect("recording is on");
    let received: Vec<(&str, Option<&str>)> = requests
        .iter()
        .map(|request| (request.url.path(), request.url.query()))
        .collect();
    let expected: Vec<(&str, Option<&str>)> = items
        .iter()
        .map(|(_, path)| (*path, Some("rank=master")))
        .collect();
    assert_eq!(received, expected);
}

#[tokio::test]
async fn item_stats_detail_sends_a_prior_etag_and_reports_not_modified() {
    let server = revalidating_server(ITEM_DETAIL_PATH, ITEM_DETAIL_ETAG, ITEM_DETAIL).await;
    let client = client_for(&server);

    let outcome = client
        .item_stats_detail("item_2", Rank::Master, ItemStatsDetailOptions::default())
        .if_none_match(ITEM_DETAIL_ETAG)
        .await
        .expect("a 304 is not an error");

    let Revalidated::NotModified(not_modified) = outcome else {
        panic!("expected not modified, got {outcome:?}");
    };
    assert_eq!(not_modified.etag.as_deref(), Some(ITEM_DETAIL_ETAG));
    assert_eq!(not_modified.cache_lifetime, Some(Duration::from_secs(300)));
    assert_eq!(
        only_if_none_match(&server).await.as_deref(),
        Some(ITEM_DETAIL_ETAG)
    );
    let (path, query) = only_request(&server).await;
    assert_eq!(path, ITEM_DETAIL_PATH);
    assert_eq!(query.as_deref(), Some("rank=master"));
}

#[tokio::test]
async fn item_stats_detail_with_a_stale_etag_returns_fresh_data() {
    let server = revalidating_server(ITEM_DETAIL_PATH, ITEM_DETAIL_ETAG, ITEM_DETAIL).await;
    let client = client_for(&server);

    let outcome = client
        .item_stats_detail("item_2", Rank::Master, ItemStatsDetailOptions::default())
        .if_none_match(ITEM_STATS_ETAG)
        .await
        .expect("item detail should load");

    let Revalidated::Fresh(response) = outcome else {
        panic!("expected fresh data, got {outcome:?}");
    };
    assert_eq!(response.data.item.item, "item_2");
    assert_eq!(response.etag.as_deref(), Some(ITEM_DETAIL_ETAG));
    assert_eq!(
        only_if_none_match(&server).await.as_deref(),
        Some(ITEM_STATS_ETAG)
    );
}

/// The body is the API's recorded 404 for an identifier that matches
/// nothing. It was recorded on a god route; the problem shape is the same
/// on every route.
#[tokio::test]
async fn item_stats_detail_of_an_unknown_item_is_an_api_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(404).set_body_raw(
            include_str!("fixtures/error.not-found-suggestions.json"),
            "application/problem+json; charset=utf-8",
        ))
        .mount(&server)
        .await;
    let client = client_for(&server);

    let error = client
        .item_stats_detail("blodforge", Rank::Master, ItemStatsDetailOptions::default())
        .await
        .expect_err("an unknown item should fail");

    assert!(
        matches!(&error, Error::Api(api) if api.status == 404 && api.code == ErrorCode::NotFound),
        "{error:?}"
    );
    let (path, query) = only_request(&server).await;
    assert_eq!(path, "/v1/stats/items/blodforge");
    assert_eq!(query.as_deref(), Some("rank=master"));
}

/// Hand-written body, not a recording: it follows the API's documented shape
/// for a starter upgrade found by a partial name. `data.requested` names the
/// upgrade that was asked for, `meta.requested` how the name was matched, the
/// starter row carries its upgrade, and the top gods are left out, as the
/// API does when it does not publish them. Unknown fields and enum values
/// must not break decoding.
#[tokio::test]
async fn item_stats_detail_tolerates_unknown_fields_unknown_enum_values_and_nulls() {
    let body = r#"{
        "data": {
            "item": "item_148", "kind": "item", "summary": null,
            "requested": "item_157",
            "slots": [
                {
                    "item": "item_148", "games": 2288, "wins": 1224, "winRate": 0.535,
                    "winRateLowerBound": 0.5145, "winRateUpperBound": 0.5553,
                    "useRate": 0.1665, "type": "starter", "tier": null, "slot": "starter",
                    "upgradesTo": "item_157", "upgradedGames": 1540,
                    "slotRank": 1, "slotItems": 11
                },
                {
                    "item": "item_148", "games": 0, "wins": 0, "winRate": null,
                    "winRateLowerBound": null, "winRateUpperBound": null,
                    "useRate": null, "type": "trinket", "tier": null, "slot": "trinket-slot",
                    "slotRank": 4, "slotItems": 0, "aSlotFieldFromTheFuture": [1, 2]
                },
                {
                    "item": "item_148", "games": 3, "wins": 1, "winRate": 0.3333,
                    "winRateLowerBound": 0.0615, "winRateUpperBound": 0.7923,
                    "useRate": 0.0002, "type": "starter", "tier": null, "slot": "unknown",
                    "slotRank": 2, "slotItems": 5
                }
            ],
            "aDataFieldFromTheFuture": "x"
        },
        "meta": {
            "notes": [{"code": "starter_family", "message": "Starter stats cover both."}],
            "release": "r1-test",
            "requested": {"input": "bumba ham", "id": "item_157", "name": "Bumba's Hammer"},
            "aMetaFieldFromTheFuture": 1
        }
    }"#;
    let server = server_with("\"hand-written\"", body).await;
    let client = client_for(&server);

    let response = client
        .item_stats_detail("bumba ham", Rank::Master, ItemStatsDetailOptions::default())
        .await
        .expect("an unknown field or enum value must not fail decoding");

    assert_eq!(response.release, "r1-test");
    let detail = response.data;
    assert_eq!(detail.computed_at, None);
    assert_eq!(detail.sample, None);
    assert!(detail.names.is_empty());
    let requested = detail.requested.expect("the partial name match");
    assert_eq!(requested.input, "bumba ham");
    assert_eq!(requested.id, "item_157");
    assert_eq!(requested.name, "Bumba's Hammer");

    let item = detail.item;
    assert_eq!(item.item, "item_148");
    assert_eq!(item.kind, ItemStatsKind::Item);
    assert_eq!(item.summary, None);
    assert_eq!(item.requested.as_deref(), Some("item_157"));
    assert_eq!(item.gods, None);
    assert!(item.aspects.is_empty());

    assert_eq!(item.slots.len(), 3);
    let starter = &item.slots[0];
    assert_eq!(starter.stats.slot, ItemSlot::Starter);
    assert_eq!(starter.stats.upgrades_to.as_deref(), Some("item_157"));
    assert_eq!(starter.stats.upgraded_games, Some(1540));
    assert_eq!((starter.slot_rank, starter.slot_items), (1, 11));
    let unknown = &item.slots[1];
    assert_eq!(unknown.stats.kind, ItemType::Unknown("trinket".to_owned()));
    assert_eq!(
        unknown.stats.slot,
        ItemSlot::Unknown("trinket-slot".to_owned())
    );
    assert_eq!(unknown.stats.win_rate, None);
    assert_eq!(unknown.stats.use_rate, None);
    assert_eq!((unknown.slot_rank, unknown.slot_items), (4, 0));
    assert_eq!(item.slots[2].stats.slot, ItemSlot::Unrecorded);
}

/// Hand-written body, not a recording: a `kind` this crate does not know,
/// and an aspect row with null rates and an unknown field.
#[tokio::test]
async fn item_stats_detail_tolerates_an_unknown_kind_and_empty_aspect_rows() {
    let body = r#"{
        "data": {
            "item": "aspect_1000", "kind": "blessing", "summary": null,
            "aspects": [{
                "aspect": "aspect_1000", "games": 0, "wins": 0, "winRate": null,
                "winRateLowerBound": null, "winRateUpperBound": null, "useRate": null,
                "god": "god_1000",
                "withoutAspect": {
                    "games": 0, "wins": 0, "winRate": null,
                    "winRateLowerBound": null, "winRateUpperBound": null,
                    "aBaselineFieldFromTheFuture": 1
                },
                "delta": null, "anAspectFieldFromTheFuture": 1
            }],
            "gods": [{
                "god": "god_1000", "games": 0, "wins": 0, "winRate": null, "useRate": null,
                "aGodFieldFromTheFuture": 1
            }]
        },
        "meta": {"release": "r1-test"}
    }"#;
    let server = server_with("\"hand-written\"", body).await;
    let client = client_for(&server);

    let item = client
        .item_stats_detail(
            "aspect_1000",
            Rank::Master,
            ItemStatsDetailOptions::default(),
        )
        .await
        .expect("an unknown kind must not fail decoding")
        .data
        .item;

    assert_eq!(item.kind, ItemStatsKind::Unknown("blessing".to_owned()));
    assert_eq!(item.kind.as_str(), "blessing");
    assert!(item.slots.is_empty());
    let aspect = &item.aspects[0];
    assert_eq!(aspect.games, 0);
    assert_eq!(aspect.win_rate, None);
    assert_eq!(aspect.use_rate, None);
    assert_eq!(aspect.without_aspect.games, 0);
    assert_eq!(aspect.without_aspect.win_rate, None);
    assert_eq!(aspect.delta, None);
    assert_eq!(aspect.excerpt, None);
    let gods = item.gods.expect("gods");
    assert_eq!(gods[0].win_rate, None);
    assert_eq!(gods[0].use_rate, None);
}
