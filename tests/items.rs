//! Item catalogue and single item fetches through the public client against
//! a local mock server.
//!
//! The fixtures are real, untrimmed `GET /v1/items` and `GET /v1/items/item_2`
//! responses recorded from release `r1797556484-e85ff0bde96f4bb4`. The `ETag`
//! and `Cache-Control` values are the ones the real API sent with them.
//!
//! No item in that release has a null icon or a value this crate does not
//! know, and the recorded single item was not found by a partial name, so the
//! tests for those cases serve small hand-written bodies instead; each says
//! so.

use std::time::Duration;

use smitebrain_api::{
    Client, Error, Item, ItemOptions, ItemStatus, ItemType, ItemsOptions, Revalidated, Role,
    StatUnit,
};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const ITEMS: &str = include_str!("fixtures/items.r1797556484-e85ff0bde96f4bb4.json");
const ITEM_2: &str = include_str!("fixtures/item.item_2.r1797556484-e85ff0bde96f4bb4.json");
/// The release the fixtures were recorded from.
const RELEASE: &str = "r1797556484-e85ff0bde96f4bb4";
/// The `ETag` headers the real API sent with each fixture, quotes included.
const ITEMS_ETAG: &str = "\"4c7b89e0e776bee9e05ac4c08f15efe624b0e30b3e2dac2b93580975a6cea50f\"";
const ITEM_2_ETAG: &str = "\"0592e16149cea760b44ea9886db638d4e1ea21588bfc6ce9ed6b6e8c144d48b5\"";
/// The `Cache-Control` header the real API sent with both fixtures.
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

async fn server_with_items() -> MockServer {
    server_with("/v1/items", ITEMS_ETAG, ITEMS).await
}

async fn server_with_item_2() -> MockServer {
    server_with("/v1/items/item_2", ITEM_2_ETAG, ITEM_2).await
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

/// An item's stat bonuses as plain tuples: key, label, value and unit.
fn stats(item: &Item) -> Vec<(&str, &str, f64, StatUnit)> {
    item.stats
        .iter()
        .map(|stat| {
            (
                stat.stat.as_str(),
                stat.label.as_str(),
                stat.value,
                stat.unit.clone(),
            )
        })
        .collect()
}

#[tokio::test]
async fn items_lists_every_item_with_id_name_icon_url_and_type() {
    let server = server_with_items().await;
    let client = client_for(&server);

    let items = client
        .items(ItemsOptions::default())
        .await
        .expect("items should load")
        .data;

    assert_eq!(items.len(), 351);
    assert!(
        items
            .iter()
            .all(|item| item.id.starts_with("item_") || item.id.starts_with("aspect_"))
    );
    assert!(items.iter().all(|item| !item.name.is_empty()));
    assert!(
        items
            .iter()
            .all(|item| !matches!(item.item_type, ItemType::Unknown(_)))
    );
    assert!(
        items
            .iter()
            .all(|item| !matches!(item.status, ItemStatus::Unknown(_)))
    );

    // Every active item in the recording has an icon; removed ones have none.
    let active = items
        .iter()
        .filter(|item| item.status == ItemStatus::Active);
    assert_eq!(active.clone().count(), 339);
    assert!(active.clone().all(|item| item.icon.is_some()));
    let removed = items
        .iter()
        .filter(|item| item.status == ItemStatus::Removed);
    assert_eq!(removed.clone().count(), 12);
    assert!(removed.clone().all(|item| item.icon.is_none()));

    let count = |item_type: ItemType| {
        items
            .iter()
            .filter(|item| item.item_type == item_type)
            .count()
    };
    assert_eq!(count(ItemType::Item), 210);
    assert_eq!(count(ItemType::Aspect), 85);
    assert_eq!(count(ItemType::Starter), 26);
    assert_eq!(count(ItemType::Consumable), 11);
    assert_eq!(count(ItemType::GodItem), 8);
    assert_eq!(count(ItemType::Relic), 6);
    assert_eq!(count(ItemType::Curio), 5);

    let first = &items[0];
    assert_eq!(first.id, "item_2");
    assert_eq!(first.name, "Adamantine Sickle");
    assert_eq!(first.item_type, ItemType::Item);
    assert_eq!(
        first.icon.as_deref(),
        Some("https://api.smitebrain.com/v1/media/items/icons/adamantine-sickle.png")
    );

    let last = &items[350];
    assert_eq!(last.id, "item_173");
    assert_eq!(last.name, "Fencer's Buckler");
}

#[tokio::test]
async fn items_carry_their_cost_stats_recipe_and_shop_filters() {
    let server = server_with_items().await;
    let client = client_for(&server);

    let items = client
        .items(ItemsOptions::default())
        .await
        .expect("items should load")
        .data;
    let find = |id: &str| {
        items
            .iter()
            .find(|item| item.id == id)
            .unwrap_or_else(|| panic!("{id} is in the fixture"))
    };

    let bloodforge = find("item_11");
    assert_eq!(bloodforge.name, "Bloodforge");
    assert_eq!(bloodforge.slug, "bloodforge");
    assert_eq!(bloodforge.game_id, Some(149));
    assert_eq!(bloodforge.status, ItemStatus::Active);
    assert_eq!(bloodforge.last_seen_patch, None);
    assert_eq!(bloodforge.item_type, ItemType::Item);
    assert_eq!(bloodforge.god, None);
    assert_eq!(bloodforge.tier, Some(3));
    assert_eq!(bloodforge.cost, Some(2650));
    assert_eq!(bloodforge.combine_cost, Some(450));
    assert_eq!(bloodforge.level_required, None);
    assert!(bloodforge.has_active_effect);
    assert_eq!(bloodforge.cooldown, Some(80.0));
    assert_eq!(
        stats(bloodforge),
        [
            ("strength", "Strength", 65.0, StatUnit::Flat),
            ("lifesteal", "Lifesteal", 7.5, StatUnit::Percent),
        ]
    );
    assert_eq!(bloodforge.primary_stat.as_deref(), Some("lifesteal"));
    assert_eq!(bloodforge.summary.as_deref(), Some("Shield yourself"));
    assert!(
        bloodforge
            .description
            .as_deref()
            .is_some_and(|text| !text.is_empty())
    );
    assert_eq!(bloodforge.keywords, ["lifesteal", "active items"]);
    assert_eq!(bloodforge.shop.categories, ["offensive"]);
    assert_eq!(
        bloodforge.shop.roles,
        [Role::Carry, Role::Jungle, Role::Mid]
    );
    assert_eq!(bloodforge.shop.stats, ["strength", "lifesteal"]);
    assert_eq!(bloodforge.builds_from, ["item_62", "item_2"]);
    assert!(bloodforge.builds_into.is_empty());
    assert_eq!(bloodforge.upgrade_of, None);
    assert_eq!(
        bloodforge.url.as_deref(),
        Some("https://smitebrain.com/items/bloodforge")
    );

    // A recipe that needs the same ingredient twice lists it twice.
    assert_eq!(find("item_83").builds_from, ["item_62", "item_62"]);

    // A relic upgrade: not bought with gold, and it names its base relic.
    let blinking_abyss = find("item_231");
    assert_eq!(blinking_abyss.cost, None);
    assert_eq!(blinking_abyss.combine_cost, None);
    assert_eq!(blinking_abyss.cooldown, Some(200.0));
    assert_eq!(blinking_abyss.upgrade_of.as_deref(), Some("item_106"));
    assert_eq!(blinking_abyss.builds_from, ["item_106", "item_230"]);
    assert_eq!(blinking_abyss.shop.categories, ["relic"]);
    assert_eq!(find("item_106").item_type, ItemType::Relic);

    // A starter upgrade with a level gate and no shop tier.
    let archmages_gem = find("item_158");
    assert_eq!(archmages_gem.item_type, ItemType::Starter);
    assert_eq!(archmages_gem.tier, None);
    assert_eq!(archmages_gem.level_required, Some(20));
    assert_eq!(archmages_gem.upgrade_of.as_deref(), Some("item_149"));

    // Aspects and god items name their god.
    let aspect = find("aspect_14");
    assert_eq!(aspect.name, "Aspect of Agony");
    assert_eq!(aspect.item_type, ItemType::Aspect);
    assert_eq!(aspect.god.as_deref(), Some("god_5"));
    assert!(aspect.stats.is_empty());
    let god_item = find("item_198");
    assert_eq!(god_item.item_type, ItemType::GodItem);
    assert_eq!(god_item.god.as_deref(), Some("god_90"));

    assert_eq!(find("item_105").item_type, ItemType::Curio);
    assert_eq!(find("item_171").item_type, ItemType::Consumable);

    // The one real item without a game ID, summary or keywords.
    let genies_lamp = find("item_1");
    assert_eq!(genies_lamp.game_id, None);
    assert_eq!(genies_lamp.summary, None);
    assert_eq!(genies_lamp.primary_stat, None);
    assert!(genies_lamp.keywords.is_empty());
    assert!(genies_lamp.has_active_effect);
}

#[tokio::test]
async fn a_removed_item_keeps_its_identity_without_a_profile() {
    let server = server_with_items().await;
    let client = client_for(&server);

    let items = client
        .items(ItemsOptions::default())
        .await
        .expect("items should load")
        .data;

    let bagua_mirror = items
        .iter()
        .find(|item| item.id == "item_4")
        .expect("Bagua Mirror");
    assert_eq!(bagua_mirror.name, "Bagua Mirror");
    assert_eq!(bagua_mirror.slug, "bagua-mirror");
    assert_eq!(bagua_mirror.game_id, Some(142));
    assert_eq!(bagua_mirror.status, ItemStatus::Removed);
    assert_eq!(bagua_mirror.last_seen_patch.as_deref(), Some("ob49"));
    assert_eq!(bagua_mirror.item_type, ItemType::Item);
    assert_eq!(bagua_mirror.cost, None);
    assert_eq!(bagua_mirror.icon, None);
    assert_eq!(bagua_mirror.url, None);
    assert!(!bagua_mirror.has_active_effect);
    assert!(bagua_mirror.stats.is_empty());
    assert!(bagua_mirror.builds_from.is_empty());
    assert!(bagua_mirror.shop.categories.is_empty());
}

#[tokio::test]
async fn items_response_carries_release_etag_and_cache_lifetime() {
    let server = server_with_items().await;
    let client = client_for(&server);

    let response = client
        .items(ItemsOptions::default())
        .await
        .expect("items should load");

    assert_eq!(response.release, RELEASE);
    assert_eq!(response.etag.as_deref(), Some(ITEMS_ETAG));
    assert_eq!(response.cache_lifetime, Some(Duration::from_secs(300)));
}

#[tokio::test]
async fn items_is_requested_from_v1_items_with_no_query_string() {
    let server = server_with_items().await;
    let client = client_for(&server);

    client
        .items(ItemsOptions::default())
        .await
        .expect("items should load");

    assert_eq!(
        only_request(&server).await,
        ("/v1/items".to_owned(), None, None)
    );
}

#[tokio::test]
async fn items_sends_a_pinned_release_as_the_release_parameter() {
    let server = server_with_items().await;
    let client = client_for(&server);

    client
        .items(ItemsOptions::new().release(RELEASE))
        .await
        .expect("items should load");

    assert_eq!(
        only_request(&server).await,
        (
            "/v1/items".to_owned(),
            Some(format!("release={RELEASE}")),
            None
        )
    );
}

#[tokio::test]
async fn items_sends_the_prior_etag_and_reports_not_modified() {
    let server = server_with_items().await;
    let client = client_for(&server);

    let outcome = client
        .items(ItemsOptions::default())
        .if_none_match(ITEMS_ETAG)
        .await
        .expect("a 304 is not an error");

    assert_eq!(
        only_request(&server).await,
        ("/v1/items".to_owned(), None, Some(ITEMS_ETAG.to_owned()))
    );
    let Revalidated::NotModified(not_modified) = outcome else {
        panic!("expected not modified, got {outcome:?}");
    };
    assert_eq!(not_modified.etag.as_deref(), Some(ITEMS_ETAG));
    assert_eq!(not_modified.cache_lifetime, Some(Duration::from_secs(300)));
}

#[tokio::test]
async fn items_with_a_stale_etag_returns_fresh_data_and_the_new_etag() {
    let server = server_with_items().await;
    let client = client_for(&server);

    let outcome = client
        .items(ItemsOptions::default())
        .if_none_match(ITEM_2_ETAG)
        .await
        .expect("items should load");

    let Revalidated::Fresh(response) = outcome else {
        panic!("expected fresh data, got {outcome:?}");
    };
    assert_eq!(response.etag.as_deref(), Some(ITEMS_ETAG));
    assert_eq!(response.release, RELEASE);
    assert_eq!(response.data.len(), 351);
}

#[tokio::test]
async fn item_returns_cost_stats_recipe_and_icon_url() {
    let server = server_with_item_2().await;
    let client = client_for(&server);

    let detail = client
        .item("item_2", ItemOptions::default())
        .await
        .expect("the item should load")
        .data;

    let item = &detail.item;
    assert_eq!(item.id, "item_2");
    assert_eq!(item.name, "Adamantine Sickle");
    assert_eq!(item.slug, "adamantine-sickle");
    assert_eq!(item.game_id, Some(140));
    assert_eq!(item.status, ItemStatus::Active);
    assert_eq!(item.item_type, ItemType::Item);
    assert_eq!(item.tier, Some(2));
    assert_eq!(item.cost, Some(1200));
    assert_eq!(item.combine_cost, Some(200));
    assert_eq!(item.level_required, None);
    assert!(!item.has_active_effect);
    assert_eq!(item.cooldown, None);
    assert_eq!(
        stats(item),
        [
            ("strength", "Strength", 10.0, StatUnit::Flat),
            ("lifesteal", "Lifesteal", 4.0, StatUnit::Percent),
        ]
    );
    assert_eq!(item.primary_stat.as_deref(), Some("strength"));
    assert_eq!(
        item.summary.as_deref(),
        Some("Gain Strength when below half health")
    );
    assert_eq!(
        item.description.as_deref(),
        Some("While Below 50% Health: +10 Strength.")
    );
    assert_eq!(item.keywords, ["strength", "lifesteal"]);
    assert_eq!(item.shop.categories, ["tier2"]);
    assert!(item.shop.roles.is_empty());
    assert_eq!(item.shop.stats, ["lifesteal", "strength"]);
    assert_eq!(item.builds_from, ["item_3", "item_57"]);
    assert_eq!(
        item.builds_into,
        ["item_11", "item_103", "item_214", "item_71"]
    );
    assert_eq!(item.upgrade_of, None);
    assert_eq!(
        item.icon.as_deref(),
        Some("https://api.smitebrain.com/v1/media/items/icons/adamantine-sickle.png")
    );
    assert_eq!(
        item.url.as_deref(),
        Some("https://smitebrain.com/items/adamantine-sickle")
    );

    // The names of the item and of every recipe step come with it.
    assert_eq!(detail.names.len(), 7);
    assert_eq!(detail.names["item_2"], "Adamantine Sickle");
    assert_eq!(detail.names["item_3"], "Axe");
    assert_eq!(detail.names["item_57"], "Scythe");
    assert_eq!(detail.names["item_11"], "Bloodforge");
    assert_eq!(detail.names["item_71"], "The Reaper");
    assert_eq!(detail.requested, None);
}

#[tokio::test]
async fn item_response_carries_release_etag_and_cache_lifetime() {
    let server = server_with_item_2().await;
    let client = client_for(&server);

    let response = client
        .item("item_2", ItemOptions::default())
        .await
        .expect("the item should load");

    assert_eq!(response.release, RELEASE);
    assert_eq!(response.etag.as_deref(), Some(ITEM_2_ETAG));
    assert_eq!(response.cache_lifetime, Some(Duration::from_secs(300)));
}

#[tokio::test]
async fn item_is_requested_from_v1_items_id_with_no_query_string() {
    let server = server_with_item_2().await;
    let client = client_for(&server);

    client
        .item("item_2", ItemOptions::default())
        .await
        .expect("the item should load");

    assert_eq!(
        only_request(&server).await,
        ("/v1/items/item_2".to_owned(), None, None)
    );
}

#[tokio::test]
async fn item_sends_a_pinned_release_as_the_release_parameter() {
    let server = server_with_item_2().await;
    let client = client_for(&server);

    client
        .item("item_2", ItemOptions::new().release(RELEASE))
        .await
        .expect("the item should load");

    assert_eq!(
        only_request(&server).await,
        (
            "/v1/items/item_2".to_owned(),
            Some(format!("release={RELEASE}")),
            None
        )
    );
}

/// The body is the recorded item, served for whatever is asked: the test is
/// about the path the client builds from a name or a slug.
#[tokio::test]
async fn item_identifier_is_sent_as_one_percent_encoded_path_segment() {
    for (identifier, expected_path) in [
        ("adamantine-sickle", "/v1/items/adamantine-sickle"),
        ("Adamantine Sickle", "/v1/items/Adamantine%20Sickle"),
        ("Archmage's Gem", "/v1/items/Archmage%27s%20Gem"),
        ("a/b?c#d%e", "/v1/items/a%2Fb%3Fc%23d%25e"),
        ("Brísingamen", "/v1/items/Br%C3%ADsingamen"),
    ] {
        let server = server_answering_anything(ITEM_2).await;
        let client = client_for(&server);

        client
            .item(identifier, ItemOptions::default())
            .await
            .expect("the item should load");

        assert_eq!(
            only_request(&server).await,
            (expected_path.to_owned(), None, None),
            "for {identifier:?}"
        );
    }
}

#[tokio::test]
async fn item_sends_the_prior_etag_and_reports_not_modified() {
    let server = server_with_item_2().await;
    let client = client_for(&server);

    let outcome = client
        .item("item_2", ItemOptions::new().release(RELEASE))
        .if_none_match(ITEM_2_ETAG)
        .await
        .expect("a 304 is not an error");

    // The options still travel with a conditional request.
    assert_eq!(
        only_request(&server).await,
        (
            "/v1/items/item_2".to_owned(),
            Some(format!("release={RELEASE}")),
            Some(ITEM_2_ETAG.to_owned())
        )
    );
    let Revalidated::NotModified(not_modified) = outcome else {
        panic!("expected not modified, got {outcome:?}");
    };
    assert_eq!(not_modified.etag.as_deref(), Some(ITEM_2_ETAG));
    assert_eq!(not_modified.cache_lifetime, Some(Duration::from_secs(300)));
}

#[tokio::test]
async fn item_with_a_stale_etag_returns_fresh_data_and_the_new_etag() {
    let server = server_with_item_2().await;
    let client = client_for(&server);

    let outcome = client
        .item("item_2", ItemOptions::default())
        .if_none_match(ITEMS_ETAG)
        .await
        .expect("the item should load");

    let Revalidated::Fresh(response) = outcome else {
        panic!("expected fresh data, got {outcome:?}");
    };
    assert_eq!(response.etag.as_deref(), Some(ITEM_2_ETAG));
    assert_eq!(response.release, RELEASE);
    assert_eq!(response.data.item.name, "Adamantine Sickle");
}

/// The body is a real `404` from the API, recorded for an unknown god ID in
/// the same release; an unknown item gets the same problem document.
#[tokio::test]
async fn an_unknown_item_is_a_not_found_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/items/item_999999"))
        .respond_with(
            ResponseTemplate::new(404)
                .insert_header("Cache-Control", "no-store")
                .set_body_raw(
                    include_str!("fixtures/not-found.r1797556484-e85ff0bde96f4bb4.json"),
                    "application/problem+json; charset=utf-8",
                ),
        )
        .mount(&server)
        .await;
    let client = client_for(&server);

    let error = client
        .item("item_999999", ItemOptions::default())
        .await
        .expect_err("an unknown item should fail");

    assert!(
        matches!(&error, Error::Api(api) if api.status == 404),
        "{error:?}"
    );
    assert_eq!(
        only_request(&server).await,
        ("/v1/items/item_999999".to_owned(), None, None)
    );
}

/// Hand-written body, not a recording: it follows the API's documented shape
/// for a path that used a unique partial name, which adds `meta.requested`.
#[tokio::test]
async fn an_item_found_by_a_partial_name_reports_what_was_matched() {
    let body = r#"{
        "data": {
            "gameId": 140, "slug": "adamantine-sickle", "name": "Adamantine Sickle",
            "status": "active", "id": "item_2", "type": "item", "god": null, "tier": 2,
            "cost": 1200, "combineCost": 200, "levelRequired": null,
            "hasActiveEffect": false, "cooldown": null, "stats": [],
            "primaryStat": "strength", "summary": null, "description": null,
            "keywords": [], "shop": {"categories": ["tier2"], "roles": [], "stats": []},
            "buildsFrom": [], "buildsInto": [], "upgradeOf": null, "icon": null,
            "url": "https://smitebrain.com/items/adamantine-sickle"
        },
        "meta": {
            "release": "r1797556484-e85ff0bde96f4bb4", "cataloguePatch": "ob50",
            "names": {"item_2": "Adamantine Sickle"},
            "requested": {"input": "adamantine", "id": "item_2", "name": "Adamantine Sickle"}
        }
    }"#;
    let server = server_answering_anything(body).await;
    let client = client_for(&server);

    let detail = client
        .item("adamantine", ItemOptions::default())
        .await
        .expect("the item should load")
        .data;

    let requested = detail.requested.expect("a partial name was matched");
    assert_eq!(requested.input, "adamantine");
    assert_eq!(requested.id, "item_2");
    assert_eq!(requested.name, "Adamantine Sickle");
    // The API documents that an icon can be null; none is in the recording.
    assert_eq!(detail.item.icon, None);
}

/// Hand-written body, not a recording: no item in the recorded release has a
/// null icon, but the API documents that one can.
#[tokio::test]
async fn an_item_with_a_null_icon_has_no_icon() {
    let body = r#"{
        "data": [{
            "gameId": null, "slug": "unpictured", "name": "Unpictured", "status": "active",
            "id": "item_9999", "type": "item", "god": null, "tier": null, "cost": null,
            "combineCost": null, "levelRequired": null, "hasActiveEffect": false,
            "cooldown": null, "stats": [], "primaryStat": null, "summary": null,
            "description": null, "keywords": [],
            "shop": {"categories": [], "roles": [], "stats": []},
            "buildsFrom": [], "buildsInto": [], "upgradeOf": null, "icon": null,
            "url": "https://smitebrain.com/items/unpictured"
        }],
        "meta": {"release": "r1797556484-e85ff0bde96f4bb4", "cataloguePatch": "ob50"}
    }"#;
    let server = server_answering_anything(body).await;
    let client = client_for(&server);

    let items = client
        .items(ItemsOptions::default())
        .await
        .expect("items should load")
        .data;

    assert_eq!(items.len(), 1);
    assert_eq!(items[0].name, "Unpictured");
    assert_eq!(items[0].icon, None);
    assert_eq!(items[0].game_id, None);
    assert_eq!(items[0].cost, None);
}

/// Hand-written body, not a recording: fields and enum values the API might
/// add later must not break decoding, for the list or for a single item.
#[tokio::test]
async fn unknown_fields_and_unknown_enum_values_are_tolerated() {
    let item = r#"{
        "gameId": 1, "slug": "future", "name": "Future", "status": "vaulted",
        "id": "item_1000", "type": "trinket", "god": null, "tier": 4, "cost": 100,
        "combineCost": 100, "levelRequired": null, "hasActiveEffect": true,
        "cooldown": 12.5,
        "stats": [{
            "stat": "luck", "label": "Luck", "value": 1.5, "unit": "stacks",
            "aStatFieldFromTheFuture": 1
        }],
        "primaryStat": "luck", "summary": null, "description": null, "keywords": [],
        "shop": {
            "categories": ["tier4"], "roles": ["mid", "roamer"], "stats": ["luck"],
            "aShopFieldFromTheFuture": []
        },
        "buildsFrom": [], "buildsInto": [], "upgradeOf": null,
        "icon": "https://api.smitebrain.com/v1/media/items/icons/future.png",
        "url": "https://smitebrain.com/items/future",
        "aFieldFromTheFuture": {"nested": [1, 2, 3]}
    }"#;
    let meta = r#"{
        "release": "r1797556484-e85ff0bde96f4bb4", "cataloguePatch": "ob50",
        "names": {"item_1000": "Future"}, "anotherNewField": true
    }"#;
    let check = |item: &Item| {
        assert_eq!(item.name, "Future");
        assert_eq!(item.status, ItemStatus::Unknown("vaulted".to_owned()));
        assert_eq!(item.item_type, ItemType::Unknown("trinket".to_owned()));
        assert_eq!(item.tier, Some(4));
        assert_eq!(item.cooldown, Some(12.5));
        assert_eq!(
            stats(item),
            [("luck", "Luck", 1.5, StatUnit::Unknown("stacks".to_owned()))]
        );
        assert_eq!(
            item.shop.roles,
            [Role::Mid, Role::Unknown("roamer".to_owned())]
        );
        assert_eq!(item.shop.categories, ["tier4"]);
    };

    let list = format!(r#"{{"data": [{item}], "meta": {meta}, "aNewTopLevelField": 1}}"#);
    let server = server_answering_anything(&list).await;
    let response = client_for(&server)
        .items(ItemsOptions::default())
        .await
        .expect("items should load");
    assert_eq!(response.release, RELEASE);
    check(&response.data[0]);

    let single = format!(r#"{{"data": {item}, "meta": {meta}, "aNewTopLevelField": 1}}"#);
    let server = server_answering_anything(&single).await;
    let response = client_for(&server)
        .item("future", ItemOptions::default())
        .await
        .expect("the item should load");
    assert_eq!(response.release, RELEASE);
    check(&response.data.item);
    assert_eq!(response.data.names["item_1000"], "Future");
}
