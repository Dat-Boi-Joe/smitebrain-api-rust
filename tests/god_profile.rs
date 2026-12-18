//! Single-god fetch, and the kit every god carries, through the public client
//! against a local mock server.
//!
//! The fixtures are real responses recorded from release
//! `r1797556484-e85ff0bde96f4bb4`: an untrimmed `GET /v1/gods/god_18`
//! (Achilles), the untrimmed `GET /v1/gods` catalogue, and the `404` the API
//! sent for `GET /v1/gods/god_999999`. The `ETag` and `Cache-Control` values
//! are the ones the real API sent with the single-god body.
//!
//! No god in that release is removed, has a null icon or carries a value this
//! crate does not know, so the tests for those cases serve small hand-written
//! bodies instead; each says so.

use std::time::Duration;

use smitebrain_api::{
    AbilityKind, Client, Error, God, GodOptions, GodStatus, GodsOptions, KitStat, Revalidated,
    StatPoint, XpThreshold,
};
use wiremock::matchers::{header, method, path, path_regex};
use wiremock::{Mock, MockServer, ResponseTemplate};

const ACHILLES: &str = include_str!("fixtures/god.god_18.r1797556484-e85ff0bde96f4bb4.json");
const GODS: &str = include_str!("fixtures/gods.r1797556484-e85ff0bde96f4bb4.json");
const NOT_FOUND: &str = include_str!("fixtures/god-not-found.r1797556484-e85ff0bde96f4bb4.json");
/// The release the fixtures were recorded from.
const RELEASE: &str = "r1797556484-e85ff0bde96f4bb4";
/// The `ETag` header the real API sent with the Achilles fixture, quotes
/// included.
const ETAG: &str = "\"793ed40ddf33694fd8882f9f132e3751f9fe7e90d8fef1818526e900930464b5\"";
/// The `Cache-Control` header the real API sent with the Achilles fixture.
const CACHE_CONTROL: &str = "public, max-age=300";

fn client_for(server: &MockServer) -> Client {
    Client::builder().base_url(server.uri()).build()
}

/// A server that answers every single-god path with `response`.
async fn server_answering(response: ResponseTemplate) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path_regex("^/v1/gods/[^/]+$"))
        .respond_with(response)
        .mount(&server)
        .await;
    server
}

async fn server_with_achilles() -> MockServer {
    server_answering(
        ResponseTemplate::new(200)
            .insert_header("ETag", ETAG)
            .insert_header("Cache-Control", CACHE_CONTROL)
            .set_body_raw(ACHILLES, "application/json"),
    )
    .await
}

/// A server that answers a single-god path with a hand-written body.
async fn server_with_body(body: &str) -> MockServer {
    server_answering(ResponseTemplate::new(200).set_body_raw(body, "application/json")).await
}

/// The whole recorded catalogue, fetched through the client.
async fn recorded_gods() -> Vec<God> {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/gods"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(GODS, "application/json"))
        .mount(&server)
        .await;
    client_for(&server)
        .gods(GodsOptions::default())
        .await
        .expect("gods should load")
        .data
}

fn god<'a>(gods: &'a [God], id: &str) -> &'a God {
    gods.iter()
        .find(|god| god.id == id)
        .unwrap_or_else(|| panic!("{id} should be in the catalogue"))
}

/// The path and query string of the only request the server received.
async fn only_request(server: &MockServer) -> (String, Option<String>) {
    let requests = server.received_requests().await.expect("recording is on");
    assert_eq!(requests.len(), 1);
    let url = &requests[0].url;
    (url.path().to_owned(), url.query().map(str::to_owned))
}

#[tokio::test]
async fn god_returns_the_identity_the_catalogue_lists() {
    let server = server_with_achilles().await;

    let achilles = client_for(&server)
        .god("god_18", GodOptions::default())
        .await
        .expect("the god should load")
        .data;

    assert_eq!(achilles.id, "god_18");
    assert_eq!(achilles.name, "Achilles");
    assert_eq!(achilles.slug, "achilles");
    assert_eq!(achilles.status, GodStatus::Active);
    assert_eq!(achilles.title.as_deref(), Some("Hero of the Trojan War"));
    assert_eq!(
        achilles.icon.as_deref(),
        Some("https://api.smitebrain.com/v1/media/gods/icons/achilles.png")
    );
}

#[tokio::test]
async fn god_returns_its_abilities_with_icons_and_descriptions() {
    let server = server_with_achilles().await;

    let achilles = client_for(&server)
        .god("god_18", GodOptions::default())
        .await
        .expect("the god should load")
        .data;

    let names: Vec<&str> = achilles.abilities.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Gift of the Gods",
            "Shield of Achilles",
            "Radiant Glory",
            "Combat Dodge",
            "Fatal Strike"
        ]
    );
    let kinds: Vec<&AbilityKind> = achilles.abilities.iter().map(|a| &a.kind).collect();
    assert_eq!(
        kinds,
        [
            &AbilityKind::Passive,
            &AbilityKind::Ability,
            &AbilityKind::Ability,
            &AbilityKind::Ability,
            &AbilityKind::Ultimate
        ]
    );
    assert!(achilles.alternate_abilities.is_empty());

    let passive = &achilles.abilities[0];
    assert_eq!(passive.slot, 0);
    assert_eq!(passive.effect.as_deref(), Some("Buff"));
    assert_eq!(passive.cooldown, None);
    assert!(passive.costs.is_empty());
    assert!(passive.values.is_empty());
    assert!(passive.scalings.is_empty());
    assert_eq!(passive.stance, None);
    assert_eq!(
        passive.icon.as_deref(),
        Some("https://api.smitebrain.com/v1/media/abilities/icons/achilles-gift-of-the-gods.png")
    );

    let shield = &achilles.abilities[1];
    assert_eq!(shield.slot, 1);
    assert_eq!(shield.effect.as_deref(), Some("Stun"));
    assert!(
        shield
            .description
            .as_deref()
            .expect("a description")
            .starts_with(
                "Punch forward with your shield, dealing 100/155/210/265/320 + 80% Strength"
            )
    );
    assert_eq!(shield.cooldown, Some(vec![14.0]));
    assert_eq!(shield.costs.len(), 1);
    assert_eq!(shield.costs[0].label, "Cost");
    assert_eq!(shield.costs[0].by_rank, [60.0, 65.0, 70.0, 75.0, 80.0]);
    assert_eq!(shield.values.len(), 3);
    assert_eq!(shield.values[0].name, "Damage");
    assert_eq!(
        shield.values[0].by_rank,
        [100.0, 155.0, 210.0, 265.0, 320.0]
    );
    assert_eq!(shield.values[1].name, "FarAwayMultiplier");
    assert_eq!(shield.values[1].by_rank, [80.0]);
    assert_eq!(shield.scalings.len(), 1);
    assert_eq!(shield.scalings[0].name, "Damage_Scaling");
    assert_eq!(shield.scalings[0].terms.len(), 1);
    assert_eq!(shield.scalings[0].terms[0].stat, Some(KitStat::Strength));
    assert_eq!(shield.scalings[0].terms[0].by_rank, [0.8]);
    assert_eq!(
        shield.icon.as_deref(),
        Some("https://api.smitebrain.com/v1/media/abilities/icons/achilles-shield-of-achilles.png")
    );

    // A cooldown that varies by rank.
    assert_eq!(
        achilles.abilities[3].cooldown,
        Some(vec![14.0, 13.5, 13.0, 12.5, 12.0])
    );
}

#[tokio::test]
async fn god_returns_its_base_stats_ratings_and_xp_curve() {
    let server = server_with_achilles().await;

    let achilles = client_for(&server)
        .god("god_18", GodOptions::default())
        .await
        .expect("the god should load")
        .data;

    let stats: Vec<&KitStat> = achilles.base_stats.iter().map(|s| &s.stat).collect();
    assert_eq!(
        stats,
        [
            &KitStat::Health,
            &KitStat::Mana,
            &KitStat::HealthRegen,
            &KitStat::ManaRegen,
            &KitStat::PhysicalProtection,
            &KitStat::MagicalProtection,
            &KitStat::MovementSpeed,
            &KitStat::BaseAttackSpeed,
            &KitStat::AttackDamage,
            &KitStat::AttackSpeed
        ]
    );
    let point = |level, value| StatPoint { level, value };
    assert_eq!(
        achilles.base_stats[0].points,
        [point(1, 661.0), point(20, 2447.0)]
    );
    assert_eq!(
        achilles.base_stats[8].points,
        [point(1, 38.496), point(12, 62.784), point(20, 80.448)]
    );

    let ratings = achilles.ratings.as_ref().expect("ratings");
    assert_eq!(ratings.offense.start, Some(2.0));
    assert_eq!(ratings.offense.potential, Some(3.0));
    assert_eq!(ratings.defense.start, Some(3.0));
    assert_eq!(ratings.defense.potential, Some(4.0));
    assert_eq!(ratings.ability.start, Some(2.0));
    assert_eq!(ratings.ability.potential, Some(4.0));
    let scaling = achilles.scaling.as_ref().expect("scaling");
    assert_eq!(scaling.strength, Some(4.0));
    assert_eq!(scaling.intelligence, Some(1.0));

    assert_eq!(achilles.xp_to_reach.len(), 20);
    assert_eq!(achilles.xp_to_reach[0], XpThreshold { level: 1, xp: 0 });
    assert_eq!(achilles.xp_to_reach[1], XpThreshold { level: 2, xp: 308 });
    assert_eq!(
        achilles.xp_to_reach[19],
        XpThreshold {
            level: 20,
            xp: 15257
        }
    );
}

#[tokio::test]
async fn god_returns_its_aspects_and_skins() {
    let server = server_with_achilles().await;

    let achilles = client_for(&server)
        .god("god_18", GodOptions::default())
        .await
        .expect("the god should load")
        .data;

    assert_eq!(achilles.aspects.len(), 1);
    let aspect = &achilles.aspects[0];
    assert_eq!(aspect.id, "aspect_27");
    assert_eq!(aspect.game_id, Some(3859));
    assert_eq!(aspect.slug, "aspect-of-prowess");
    assert_eq!(aspect.name, "Aspect of Prowess");
    assert!(
        aspect
            .description
            .as_deref()
            .expect("a description")
            .starts_with("Combat Dodge can now be recast")
    );
    assert_eq!(
        aspect.icon.as_deref(),
        Some("https://api.smitebrain.com/v1/media/items/icons/aspect-of-prowess.png")
    );

    assert_eq!(achilles.default_skin.as_deref(), Some("skin_1"));
    assert_eq!(achilles.skins.len(), 2);
    let base = &achilles.skins[0];
    assert_eq!(base.id, "skin_1");
    assert_eq!(base.game_id, Some(2232));
    assert_eq!(base.name, "Achilles");
    assert_eq!(base.rarity, Some(0));
    assert_eq!(base.source, None);
    assert!(base.recolors.is_empty());
    assert_eq!(
        base.image.as_deref(),
        Some("https://api.smitebrain.com/v1/media/skins/cards/achilles-achilles.png")
    );
    let soul_piercer = &achilles.skins[1];
    assert_eq!(soul_piercer.id, "skin_2");
    assert_eq!(soul_piercer.name, "Soul Piercer");
    assert_eq!(soul_piercer.rarity, Some(6));
    assert_eq!(
        soul_piercer.source.as_deref(),
        Some("wandering market: soul piercer")
    );
    assert_eq!(soul_piercer.recolors.len(), 3);
    assert_eq!(soul_piercer.recolors[0].id, "skin_3");
    assert_eq!(soul_piercer.recolors[0].game_id, Some(5701));
    assert_eq!(
        soul_piercer.recolors[0].name,
        "Soul Piercer - Frigid Warden"
    );
}

#[tokio::test]
async fn god_response_carries_release_etag_and_cache_lifetime() {
    let server = server_with_achilles().await;

    let response = client_for(&server)
        .god("god_18", GodOptions::default())
        .await
        .expect("the god should load");

    assert_eq!(response.release, RELEASE);
    assert_eq!(response.etag.as_deref(), Some(ETAG));
    assert_eq!(response.cache_lifetime, Some(Duration::from_secs(300)));
}

#[tokio::test]
async fn god_is_requested_by_id_with_no_query_string() {
    let server = server_with_achilles().await;

    client_for(&server)
        .god("god_18", GodOptions::default())
        .await
        .expect("the god should load");

    assert_eq!(
        only_request(&server).await,
        ("/v1/gods/god_18".to_owned(), None)
    );
}

#[tokio::test]
async fn god_can_be_requested_by_slug() {
    let server = server_with_achilles().await;

    client_for(&server)
        .god(String::from("achilles"), GodOptions::default())
        .await
        .expect("the god should load");

    assert_eq!(
        only_request(&server).await,
        ("/v1/gods/achilles".to_owned(), None)
    );
}

/// The API also takes a display name. Whatever is passed stays one path
/// segment: nothing in it can add a segment or a query string.
#[tokio::test]
async fn a_god_identifier_is_percent_encoded_into_one_path_segment() {
    let server = server_with_achilles().await;
    let client = client_for(&server);

    client
        .god("Hua Mulan", GodOptions::default())
        .await
        .expect("the god should load");
    client
        .god("Cú Chulainn's/a?b=c#d%e", GodOptions::default())
        .await
        .expect("the god should load");

    let requests = server.received_requests().await.expect("recording is on");
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].url.path(), "/v1/gods/Hua%20Mulan");
    assert_eq!(requests[0].url.query(), None);
    assert_eq!(
        requests[1].url.path(),
        "/v1/gods/C%C3%BA%20Chulainn%27s%2Fa%3Fb%3Dc%23d%25e"
    );
    assert_eq!(requests[1].url.query(), None);
    assert_eq!(requests[1].url.fragment(), None);
}

#[tokio::test]
async fn a_pinned_release_is_sent_as_the_release_parameter() {
    let server = server_with_achilles().await;

    client_for(&server)
        .god("god_18", GodOptions::new().release(RELEASE))
        .await
        .expect("the god should load");

    assert_eq!(
        only_request(&server).await,
        (
            "/v1/gods/god_18".to_owned(),
            Some("release=r1797556484-e85ff0bde96f4bb4".to_owned())
        )
    );
}

/// The body and headers are the real `404` the API sent for this ID.
#[tokio::test]
async fn an_unknown_god_is_a_not_found_error() {
    let server = server_answering(
        ResponseTemplate::new(404)
            .insert_header("Cache-Control", "no-store")
            .set_body_raw(NOT_FOUND, "application/problem+json; charset=utf-8"),
    )
    .await;

    let error = client_for(&server)
        .god("god_999999", GodOptions::default())
        .await
        .expect_err("an unknown god should fail");

    assert_eq!(
        only_request(&server).await,
        ("/v1/gods/god_999999".to_owned(), None)
    );
    assert!(
        matches!(&error, Error::Api(api) if api.status == 404),
        "{error:?}"
    );
}

/// The mock answers like the real API: `304` with no body when
/// `If-None-Match` carries the `ETag`, the full body otherwise.
async fn revalidating_server() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/gods/god_18"))
        .and(header("If-None-Match", ETAG))
        .respond_with(
            ResponseTemplate::new(304)
                .insert_header("ETag", ETAG)
                .insert_header("Cache-Control", CACHE_CONTROL),
        )
        .with_priority(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/gods/god_18"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("ETag", ETAG)
                .insert_header("Cache-Control", CACHE_CONTROL)
                .set_body_raw(ACHILLES, "application/json"),
        )
        .mount(&server)
        .await;
    server
}

#[tokio::test]
async fn god_sends_the_prior_etag_and_reports_not_modified() {
    let server = revalidating_server().await;

    let outcome = client_for(&server)
        .god("god_18", GodOptions::new().release(RELEASE))
        .if_none_match(ETAG)
        .await
        .expect("a 304 is not an error");

    let requests = server.received_requests().await.expect("recording is on");
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests[0]
            .headers
            .get("if-none-match")
            .map(|value| value.to_str().expect("a text header")),
        Some(ETAG)
    );
    // The options still travel with a conditional request.
    assert_eq!(requests[0].url.path(), "/v1/gods/god_18");
    assert_eq!(
        requests[0].url.query(),
        Some("release=r1797556484-e85ff0bde96f4bb4")
    );
    let Revalidated::NotModified(not_modified) = outcome else {
        panic!("expected not modified, got {outcome:?}");
    };
    assert_eq!(not_modified.etag.as_deref(), Some(ETAG));
    assert_eq!(not_modified.cache_lifetime, Some(Duration::from_secs(300)));
}

#[tokio::test]
async fn god_with_a_stale_etag_returns_fresh_data_and_the_new_etag() {
    let server = revalidating_server().await;
    // A real `ETag` for another resource: it no longer matches.
    let stale = "\"f2be40597d82375eb10cc89731eddf0a7b929b911613d5c456f2a10d25310b35\"";

    let outcome = client_for(&server)
        .god("god_18", GodOptions::default())
        .if_none_match(stale)
        .await
        .expect("the god should load");

    let Revalidated::Fresh(response) = outcome else {
        panic!("expected fresh data, got {outcome:?}");
    };
    assert_eq!(response.etag.as_deref(), Some(ETAG));
    assert_eq!(response.release, RELEASE);
    assert_eq!(response.data.abilities.len(), 5);
}

/// Hand-written body, not a recording: fields and values the API might add
/// later must not break decoding, and URLs it documents as nullable can be
/// null.
#[tokio::test]
async fn unknown_fields_and_values_and_null_urls_in_the_kit_are_tolerated() {
    let body = r#"{
        "data": {
            "gameId": 1, "slug": "future", "name": "Future", "status": "active",
            "id": "god_1000", "title": "Yet to Come", "pantheon": null,
            "summary": null, "bio": null, "lore": null, "recommendedRoles": [],
            "range": null, "basicAttack": null, "resource": null, "classes": null,
            "descriptors": [],
            "ratings": {
                "offense": {"start": 2.5, "potential": null, "peak": 9},
                "defense": {"start": null, "potential": null},
                "ability": {"start": 1, "potential": 5},
                "utility": {"start": 1, "potential": 1}
            },
            "scaling": {"strength": null, "intelligence": 3, "luck": 2},
            "baseStats": [
                {"stat": "luck", "points": [[1, 1.5], [20, 30]], "curve": "linear"}
            ],
            "xpToReach": [[1, 0], [2, 308]],
            "abilities": [{
                "slot": 6, "kind": "transformation", "effect": null,
                "name": "Nameless", "description": null, "cooldown": null,
                "costs": [{"label": "Cost", "byRank": [10], "resource": "luck"}],
                "values": [{"name": "Damage", "byRank": [1, 2], "unit": "flat"}],
                "scalings": [{
                    "name": "Damage_Scaling",
                    "terms": [
                        {"stat": null, "byRank": [0.5]},
                        {"stat": "luck", "byRank": [0.1], "cap": 3}
                    ],
                    "aNewScalingField": 1
                }],
                "icon": null,
                "aNewAbilityField": [1, 2, 3]
            }],
            "alternateAbilities": [],
            "aspects": [{
                "gameId": null, "slug": "aspect-of-nothing", "name": "Aspect of Nothing",
                "id": "aspect_999", "description": null, "icon": null, "tier": 2
            }],
            "defaultSkin": null,
            "skins": [{
                "id": "skin_9999", "gameId": null, "name": "Unseen", "rarity": null,
                "source": null,
                "recolors": [{"id": "skin_10000", "gameId": null, "name": "Unseen - Red", "hue": 0}],
                "image": null, "voicePack": true
            }],
            "icon": null,
            "url": "https://smitebrain.com/gods/future",
            "aFieldFromTheFuture": {"nested": true}
        },
        "meta": {
            "release": "r1797556484-e85ff0bde96f4bb4", "cataloguePatch": "ob50",
            "names": {"god_1000": "Future"},
            "requested": {"input": "futur", "id": "god_1000", "name": "Future"},
            "anotherNewField": true
        }
    }"#;
    let server = server_with_body(body).await;

    let response = client_for(&server)
        .god("futur", GodOptions::default())
        .await
        .expect("the god should load");

    assert_eq!(response.release, RELEASE);
    let god = response.data;
    assert_eq!(god.name, "Future");
    assert_eq!(god.icon, None);

    let ratings = god.ratings.expect("ratings");
    assert_eq!(ratings.offense.start, Some(2.5));
    assert_eq!(ratings.offense.potential, None);
    assert_eq!(ratings.defense.start, None);
    let scaling = god.scaling.expect("scaling");
    assert_eq!(scaling.strength, None);
    assert_eq!(scaling.intelligence, Some(3.0));

    assert_eq!(god.base_stats[0].stat, KitStat::Unknown("luck".to_owned()));
    assert_eq!(god.base_stats[0].points[1].value, 30.0);

    let ability = &god.abilities[0];
    assert_eq!(
        ability.kind,
        AbilityKind::Unknown("transformation".to_owned())
    );
    assert_eq!(ability.effect, None);
    assert_eq!(ability.description, None);
    assert_eq!(ability.icon, None);
    assert_eq!(ability.scalings[0].terms[0].stat, None);
    assert_eq!(
        ability.scalings[0].terms[1].stat,
        Some(KitStat::Unknown("luck".to_owned()))
    );

    assert_eq!(god.aspects[0].game_id, None);
    assert_eq!(god.aspects[0].description, None);
    assert_eq!(god.aspects[0].icon, None);
    assert_eq!(god.skins[0].image, None);
    assert_eq!(god.skins[0].rarity, None);
    assert_eq!(god.skins[0].recolors[0].game_id, None);
}

/// Hand-written body, not a recording: the API documents that a removed god
/// keeps only its reserved identity, and no god is removed in the recording.
#[tokio::test]
async fn a_removed_god_has_no_kit() {
    let body = r#"{
        "data": {
            "gameId": 2, "slug": "gone", "name": "Gone", "status": "removed",
            "lastSeenPatch": "ob49", "id": "god_1001"
        },
        "meta": {
            "release": "r1797556484-e85ff0bde96f4bb4", "cataloguePatch": "ob50",
            "names": {"god_1001": "Gone"}
        }
    }"#;
    let server = server_with_body(body).await;

    let gone = client_for(&server)
        .god("gone", GodOptions::default())
        .await
        .expect("the god should load")
        .data;

    assert_eq!(gone.id, "god_1001");
    assert_eq!(gone.status, GodStatus::Removed);
    assert_eq!(gone.last_seen_patch.as_deref(), Some("ob49"));
    assert_eq!(gone.ratings, None);
    assert_eq!(gone.scaling, None);
    assert!(gone.base_stats.is_empty());
    assert!(gone.xp_to_reach.is_empty());
    assert!(gone.abilities.is_empty());
    assert!(gone.alternate_abilities.is_empty());
    assert!(gone.aspects.is_empty());
    assert!(gone.skins.is_empty());

    // A removed god survives a round trip through JSON too.
    let stored = serde_json::to_string(&gone).expect("a god serializes");
    let restored: God = serde_json::from_str(&stored).expect("a stored god deserializes");
    assert_eq!(restored, gone);
}

#[tokio::test]
async fn every_god_in_the_catalogue_carries_its_kit() {
    let gods = recorded_gods().await;

    assert_eq!(gods.len(), 98);
    for god in &gods {
        assert!(god.abilities.len() >= 5, "{}", god.name);
        assert_eq!(god.abilities[0].kind, AbilityKind::Passive, "{}", god.name);
        assert!(
            god.abilities.iter().all(|a| a.icon.is_some()),
            "{}",
            god.name
        );
        assert!(
            god.abilities.iter().all(|a| a.stance.is_none()),
            "{}",
            god.name
        );
        assert!(
            god.alternate_abilities.iter().all(|a| a.stance.is_some()),
            "{}",
            god.name
        );
        assert_eq!(god.base_stats.len(), 10, "{}", god.name);
        assert_eq!(god.xp_to_reach.len(), 20, "{}", god.name);
        assert!(god.ratings.is_some(), "{}", god.name);
        assert!(god.scaling.is_some(), "{}", god.name);
        assert!(!god.skins.is_empty(), "{}", god.name);
        assert!(
            god.skins.iter().all(|skin| skin.image.is_some()),
            "{}",
            god.name
        );
        assert!(
            god.skins
                .iter()
                .any(|skin| Some(&skin.id) == god.default_skin.as_ref()),
            "{}",
            god.name
        );
    }

    // Nothing in the recording falls through to a catch-all variant.
    let unknown_stat = |stat: &KitStat| matches!(stat, KitStat::Unknown(_));
    for god in &gods {
        assert!(
            !god.base_stats.iter().any(|s| unknown_stat(&s.stat)),
            "{}",
            god.name
        );
        for ability in god.abilities.iter().chain(&god.alternate_abilities) {
            assert!(
                !matches!(ability.kind, AbilityKind::Unknown(_)),
                "{} {}",
                god.name,
                ability.name
            );
            let mut terms = ability.scalings.iter().flat_map(|s| &s.terms);
            assert!(
                !terms.any(|term| term.stat.as_ref().is_some_and(unknown_stat)),
                "{} {}",
                god.name,
                ability.name
            );
        }
    }

    let count = |f: fn(&God) -> usize| gods.iter().map(f).sum::<usize>();
    assert_eq!(count(|god| god.abilities.len()), 491);
    assert_eq!(count(|god| god.alternate_abilities.len()), 23);
    assert_eq!(count(|god| god.aspects.len()), 85);
    assert_eq!(count(|god| god.skins.len()), 348);
    assert_eq!(
        count(|god| god.skins.iter().map(|skin| skin.recolors.len()).sum()),
        402
    );
}

#[tokio::test]
async fn catalogue_gods_carry_literal_kit_values() {
    let gods = recorded_gods().await;

    // The docs' own example: Thor's second ability.
    let thor = god(&gods, "god_87");
    let rift = &thor.abilities[2];
    assert_eq!(rift.slot, 2);
    assert_eq!(rift.kind, AbilityKind::Ability);
    assert_eq!(rift.effect.as_deref(), Some("Stun"));
    assert_eq!(rift.name, "Tectonic Rift");
    assert_eq!(rift.cooldown, Some(vec![15.0]));
    assert_eq!(rift.costs[0].by_rank, [60.0]);
    assert_eq!(rift.values[0].by_rank, [30.0, 50.0, 70.0, 90.0, 110.0]);
    assert_eq!(rift.scalings[0].terms[0].by_rank, [0.3]);
    assert_eq!(
        rift.icon.as_deref(),
        Some("https://api.smitebrain.com/v1/media/abilities/icons/thor-tectonic-rift.png")
    );
    assert_eq!(thor.aspects[0].id, "aspect_31");
    assert_eq!(thor.aspects[0].name, "Aspect of Thunderstruck");
    assert_eq!(
        thor.aspects[0].icon.as_deref(),
        Some("https://api.smitebrain.com/v1/media/items/icons/aspect-of-thunderstruck.png")
    );
    assert_eq!(thor.skins[0].id, "skin_642");
    assert_eq!(thor.skins[0].name, "Frosted Fury");
    assert_eq!(thor.skins[0].game_id, Some(3841));
    assert_eq!(thor.skins[0].rarity, Some(3));
    assert_eq!(
        thor.skins[0].image.as_deref(),
        Some("https://api.smitebrain.com/v1/media/skins/cards/thor-frosted-fury.png")
    );
    // A real null rating: the game files rate Thor's Strength only.
    let scaling = thor.scaling.as_ref().expect("scaling");
    assert_eq!(scaling.strength, Some(4.0));
    assert_eq!(scaling.intelligence, None);
    let ratings = thor.ratings.as_ref().expect("ratings");
    assert_eq!(ratings.defense.start, Some(2.0));
    assert_eq!(ratings.defense.potential, Some(1.0));

    // Stances: Hel's Light Stance replaces slots 1 to 3, and those
    // replacements have no icon of their own.
    let hel = god(&gods, "god_47");
    assert_eq!(hel.name, "Hel");
    let light: Vec<(u32, &str, Option<&str>)> = hel
        .alternate_abilities
        .iter()
        .map(|a| (a.slot, a.name.as_str(), a.stance.as_deref()))
        .collect();
    assert_eq!(
        light,
        [
            (1, "Restoration", Some("Light Stance")),
            (2, "Cleanse", Some("Light Stance")),
            (3, "Inspire", Some("Light Stance"))
        ]
    );
    assert!(hel.alternate_abilities.iter().all(|a| a.icon.is_none()));
    assert_eq!(
        hel.alternate_abilities[1].cooldown,
        Some(vec![16.0, 15.0, 14.0, 13.0, 12.0])
    );
    assert_eq!(hel.alternate_abilities[1].values[0].name, "EffectDuration");
    assert_eq!(hel.alternate_abilities[1].values[0].by_rank, [1.5]);
    // A passive with no effect label.
    assert_eq!(hel.abilities[0].name, "Stance Attunement");
    assert_eq!(hel.abilities[0].effect, None);

    // An alternate ability that does have an icon.
    let amaterasu = gods.iter().find(|g| g.name == "Amaterasu").expect("her");
    assert_eq!(
        amaterasu.alternate_abilities[0].icon.as_deref(),
        Some("https://api.smitebrain.com/v1/media/abilities/icons/amaterasu-divine-presence.png")
    );

    // A sixth ability: a second ultimate at slot 5.
    let mordred = gods.iter().find(|g| g.name == "Mordred").expect("him");
    assert_eq!(mordred.abilities.len(), 6);
    assert_eq!(mordred.abilities[5].slot, 5);
    assert_eq!(mordred.abilities[5].kind, AbilityKind::Ultimate);
    assert_eq!(mordred.abilities[5].name, "Pursue the Weak");
    assert_eq!(mordred.abilities[5].cooldown, None);

    // Several costs on one ability, and scaling on stats other than
    // Strength and Intelligence.
    let apollo = god(&gods, "god_22");
    let across = apollo
        .abilities
        .iter()
        .find(|a| a.name == "Across the Sky")
        .expect("Across the Sky");
    let labels: Vec<&str> = across.costs.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(labels, ["Cost", "Cost Per Second"]);
    assert_eq!(across.costs[1].by_rank, [35.0, 40.0, 45.0, 50.0, 55.0]);
    let osiris = gods.iter().find(|g| g.name == "Osiris").expect("him");
    let sickle = osiris
        .abilities
        .iter()
        .find(|a| a.name == "Sickle Strike")
        .expect("Sickle Strike");
    let terms: Vec<(Option<&KitStat>, &[f64])> = sickle.scalings[0]
        .terms
        .iter()
        .map(|term| (term.stat.as_ref(), term.by_rank.as_slice()))
        .collect();
    assert_eq!(
        terms,
        [
            (Some(&KitStat::Strength), &[0.45][..]),
            (Some(&KitStat::PhysicalProtectionItem), &[0.35][..]),
            (Some(&KitStat::MagicalProtectionItem), &[0.35][..])
        ]
    );

    // A god with no aspect, and the one skin whose rarity the game omits.
    assert!(god(&gods, "god_14").aspects.is_empty());
    let nut = gods.iter().find(|g| g.name == "Nut").expect("her");
    let base = nut.skins.iter().find(|s| s.id == "skin_523").expect("skin");
    assert_eq!(base.rarity, None);
    assert_eq!(
        base.image.as_deref(),
        Some("https://api.smitebrain.com/v1/media/skins/cards/nut-nut.png")
    );
}

/// The single-god endpoint and the catalogue describe a god identically.
#[tokio::test]
async fn the_catalogue_entry_equals_the_single_god_response() {
    let gods = recorded_gods().await;
    let server = server_with_achilles().await;

    let achilles = client_for(&server)
        .god("god_18", GodOptions::default())
        .await
        .expect("the god should load")
        .data;

    assert_eq!(&achilles, god(&gods, "god_18"));
}

/// Callers store gods on disk: nothing of the kit may be lost on the way.
#[tokio::test]
async fn a_stored_catalogue_round_trips_with_its_kit() {
    let gods = recorded_gods().await;

    let stored = serde_json::to_string(&gods).expect("gods serialize");
    let restored: Vec<God> = serde_json::from_str(&stored).expect("stored gods deserialize");

    assert_eq!(restored, gods);
    let thor = god(&restored, "god_87");
    assert_eq!(thor.abilities[2].name, "Tectonic Rift");
    assert_eq!(thor.base_stats.len(), 10);
    assert_eq!(thor.aspects[0].id, "aspect_31");
    assert_eq!(thor.skins[0].id, "skin_642");
    assert_eq!(thor.xp_to_reach.len(), 20);

    // What is written uses the API's own field names and shapes, so a store
    // written from the typed data reads like the API's response.
    let value: serde_json::Value = serde_json::from_str(&stored).expect("valid JSON");
    let recorded: serde_json::Value = serde_json::from_str(GODS).expect("valid JSON");
    let (written, original) = (&value[0], &recorded["data"][0]);
    for field in [
        "ratings",
        "scaling",
        "baseStats",
        "xpToReach",
        "abilities",
        "alternateAbilities",
        "aspects",
        "skins",
    ] {
        assert_eq!(
            written[field].to_string().replace(".0", ""),
            original[field].to_string().replace(".0", ""),
            "{field}"
        );
    }
}
