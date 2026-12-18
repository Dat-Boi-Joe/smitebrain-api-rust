//! God catalogue fetch through the public client against a local mock server.
//!
//! The fixture is a real, untrimmed `GET /v1/gods` response recorded from
//! release `r1797556484-e85ff0bde96f4bb4`. The `ETag` and `Cache-Control`
//! values are the ones the real API sent with it.
//!
//! No god in that release has a null icon, a removed status or an enum value
//! this crate does not know, so the tests for those cases serve small
//! hand-written bodies instead; each says so.

use std::time::Duration;

use smitebrain_api::{
    AttackRange, Client, DamageType, Error, GodStatus, GodsOptions, Resource, Role,
};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const GODS: &str = include_str!("fixtures/gods.r1797556484-e85ff0bde96f4bb4.json");
/// The release the fixture was recorded from.
const RELEASE: &str = "r1797556484-e85ff0bde96f4bb4";
/// The `ETag` header the real API sent with the fixture, quotes included.
const ETAG: &str = "\"f2be40597d82375eb10cc89731eddf0a7b929b911613d5c456f2a10d25310b35\"";
/// The `Cache-Control` header the real API sent with the fixture.
const CACHE_CONTROL: &str = "public, max-age=300";

fn client_for(server: &MockServer) -> Client {
    Client::builder().base_url(server.uri()).build()
}

async fn server_answering(response: ResponseTemplate) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/gods"))
        .respond_with(response)
        .mount(&server)
        .await;
    server
}

async fn server_with_gods() -> MockServer {
    server_answering(
        ResponseTemplate::new(200)
            .insert_header("ETag", ETAG)
            .insert_header("Cache-Control", CACHE_CONTROL)
            .set_body_raw(GODS, "application/json"),
    )
    .await
}

#[tokio::test]
async fn gods_lists_every_god_with_id_name_and_icon_url() {
    let server = server_with_gods().await;
    let client = client_for(&server);

    let gods = client
        .gods(GodsOptions::default())
        .await
        .expect("gods should load")
        .data;

    assert_eq!(gods.len(), 98);
    assert!(gods.iter().all(|god| god.id.starts_with("god_")));
    assert!(gods.iter().all(|god| !god.name.is_empty()));
    assert!(gods.iter().all(|god| god.icon.is_some()));

    let first = &gods[0];
    assert_eq!(first.id, "god_18");
    assert_eq!(first.name, "Achilles");
    assert_eq!(
        first.icon.as_deref(),
        Some("https://api.smitebrain.com/v1/media/gods/icons/achilles.png")
    );

    let last = &gods[97];
    assert_eq!(last.id, "god_14");
    assert_eq!(last.name, "Zeus");
    assert_eq!(
        last.icon.as_deref(),
        Some("https://api.smitebrain.com/v1/media/gods/icons/zeus.png")
    );
}

#[tokio::test]
async fn gods_carry_their_identity_and_classification() {
    let server = server_with_gods().await;
    let client = client_for(&server);

    let gods = client
        .gods(GodsOptions::default())
        .await
        .expect("gods should load")
        .data;

    let zeus = gods.iter().find(|god| god.id == "god_14").expect("Zeus");
    assert_eq!(zeus.game_id, Some(14));
    assert_eq!(zeus.slug, "zeus");
    assert_eq!(zeus.status, GodStatus::Active);
    assert_eq!(zeus.last_seen_patch, None);
    assert_eq!(zeus.title.as_deref(), Some("God of the Sky"));
    assert_eq!(zeus.pantheon.as_deref(), Some("Greek"));
    assert_eq!(
        zeus.summary.as_deref(),
        Some("Hurls Lightning Bolts and Detonates Charges")
    );
    assert_eq!(zeus.recommended_roles, [Role::Mid]);
    assert_eq!(zeus.range, Some(AttackRange::Ranged));
    assert_eq!(zeus.basic_attack, Some(DamageType::Magical));
    assert_eq!(zeus.resource, Some(Resource::Mana));
    assert_eq!(
        zeus.classes,
        Some(vec!["nuker".to_owned(), "sharpshooter".to_owned()])
    );
    assert_eq!(zeus.descriptors, ["ranged"]);
    assert_eq!(zeus.default_skin.as_deref(), Some("skin_726"));
    assert_eq!(
        zeus.url.as_deref(),
        Some("https://smitebrain.com/gods/zeus")
    );

    let achilles = &gods[0];
    assert_eq!(achilles.recommended_roles, [Role::Solo, Role::Jungle]);
    assert_eq!(achilles.range, Some(AttackRange::Melee));
    assert_eq!(achilles.basic_attack, Some(DamageType::Physical));

    // Real nulls and the rarer resources in the fixture.
    let apollo = gods.iter().find(|god| god.id == "god_22").expect("Apollo");
    assert_eq!(apollo.classes, None);
    let cu_chulainn = gods.iter().find(|god| god.id == "god_35").expect("Cu");
    assert_eq!(cu_chulainn.resource, Some(Resource::Rage));
    let yemoja = gods.iter().find(|god| god.id == "god_92").expect("Yemoja");
    assert_eq!(yemoja.resource, Some(Resource::Omi));
}

#[tokio::test]
async fn gods_response_carries_release_etag_and_cache_lifetime() {
    let server = server_with_gods().await;
    let client = client_for(&server);

    let response = client
        .gods(GodsOptions::default())
        .await
        .expect("gods should load");

    assert_eq!(response.release, RELEASE);
    assert_eq!(response.etag.as_deref(), Some(ETAG));
    assert_eq!(response.cache_lifetime, Some(Duration::from_secs(300)));
}

#[tokio::test]
async fn gods_etag_and_cache_lifetime_are_absent_without_the_headers() {
    let server =
        server_answering(ResponseTemplate::new(200).set_body_raw(GODS, "application/json")).await;
    let client = client_for(&server);

    let response = client
        .gods(GodsOptions::default())
        .await
        .expect("gods should load");

    assert_eq!(response.release, RELEASE);
    assert_eq!(response.etag, None);
    assert_eq!(response.cache_lifetime, None);
}

#[tokio::test]
async fn gods_is_requested_from_v1_gods_with_no_query_string() {
    let server = server_with_gods().await;
    let client = client_for(&server);

    client
        .gods(GodsOptions::default())
        .await
        .expect("gods should load");

    let requests = server.received_requests().await.expect("recording is on");
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].url.path(), "/v1/gods");
    assert_eq!(requests[0].url.query(), None);
}

#[tokio::test]
async fn a_pinned_release_is_sent_as_the_release_parameter() {
    let server = server_with_gods().await;
    let client = client_for(&server);

    client
        .gods(GodsOptions::new().release(RELEASE))
        .await
        .expect("gods should load");

    let requests = server.received_requests().await.expect("recording is on");
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].url.path(), "/v1/gods");
    assert_eq!(
        requests[0].url.query(),
        Some("release=r1797556484-e85ff0bde96f4bb4")
    );
}

/// The body is the real `410` the API sent for a request pinned to a release
/// older than the recorded one.
#[tokio::test]
async fn a_pin_to_an_expired_release_is_an_error_with_status_410() {
    let server = server_answering(
        ResponseTemplate::new(410)
            .insert_header("Cache-Control", "no-store")
            .set_body_raw(
                include_str!("fixtures/release-expired.r1797556484-e85ff0bde96f4bb4.json"),
                "application/problem+json; charset=utf-8",
            ),
    )
    .await;
    let client = client_for(&server);

    let error = client
        .gods(GodsOptions::new().release("r1700000000-0000000000000000"))
        .await
        .expect_err("an expired release should fail");

    assert!(
        matches!(&error, Error::Api(api) if api.status == 410),
        "{error:?}"
    );
}

/// Hand-written body, not a recording: no god in the recorded release has a
/// null icon, but the API documents that one can.
#[tokio::test]
async fn a_god_with_a_null_icon_has_no_icon() {
    let body = r#"{
        "data": [{
            "gameId": null, "slug": "nobody", "name": "Nobody", "status": "active",
            "id": "god_999", "title": "The Unpictured", "pantheon": null,
            "summary": null, "bio": null, "lore": null, "recommendedRoles": [],
            "range": null, "basicAttack": null, "resource": null, "classes": null,
            "descriptors": [], "defaultSkin": null, "icon": null,
            "url": "https://smitebrain.com/gods/nobody"
        }],
        "meta": {"release": "r1797556484-e85ff0bde96f4bb4", "cataloguePatch": "ob50"}
    }"#;
    let server =
        server_answering(ResponseTemplate::new(200).set_body_raw(body, "application/json")).await;
    let client = client_for(&server);

    let gods = client
        .gods(GodsOptions::default())
        .await
        .expect("gods should load")
        .data;

    assert_eq!(gods.len(), 1);
    assert_eq!(gods[0].name, "Nobody");
    assert_eq!(gods[0].icon, None);
    assert_eq!(gods[0].game_id, None);
    assert_eq!(gods[0].range, None);
    assert_eq!(gods[0].resource, None);
}

/// Hand-written body, not a recording: fields and enum values the API might
/// add later must not break decoding.
#[tokio::test]
async fn unknown_fields_and_unknown_enum_values_are_tolerated() {
    let body = r#"{
        "data": [{
            "gameId": 1, "slug": "future", "name": "Future", "status": "reworking",
            "id": "god_1000", "title": "Yet to Come", "pantheon": "Atlantean",
            "recommendedRoles": ["mid", "roamer"],
            "range": "global", "basicAttack": "true", "resource": "focus",
            "classes": [], "descriptors": [], "defaultSkin": null,
            "icon": "https://api.smitebrain.com/v1/media/gods/icons/future.png",
            "url": "https://smitebrain.com/gods/future",
            "aFieldFromTheFuture": {"nested": [1, 2, 3]}
        }],
        "meta": {
            "release": "r1797556484-e85ff0bde96f4bb4",
            "cataloguePatch": "ob50",
            "anotherNewField": true
        },
        "aNewTopLevelField": "ignored"
    }"#;
    let server =
        server_answering(ResponseTemplate::new(200).set_body_raw(body, "application/json")).await;
    let client = client_for(&server);

    let response = client
        .gods(GodsOptions::default())
        .await
        .expect("gods should load");

    assert_eq!(response.release, RELEASE);
    let god = &response.data[0];
    assert_eq!(god.name, "Future");
    assert_eq!(god.status, GodStatus::Unknown("reworking".to_owned()));
    assert_eq!(
        god.recommended_roles,
        [Role::Mid, Role::Unknown("roamer".to_owned())]
    );
    assert_eq!(god.range, Some(AttackRange::Unknown("global".to_owned())));
    assert_eq!(
        god.basic_attack,
        Some(DamageType::Unknown("true".to_owned()))
    );
    assert_eq!(god.resource, Some(Resource::Unknown("focus".to_owned())));
}

/// Hand-written body, not a recording: the API documents that a removed god
/// keeps only its reserved identity, and no god is removed in the recording.
#[tokio::test]
async fn a_removed_god_keeps_its_identity_without_a_profile() {
    let body = r#"{
        "data": [{
            "gameId": 2, "slug": "gone", "name": "Gone", "status": "removed",
            "lastSeenPatch": "ob49", "id": "god_1001"
        }],
        "meta": {"release": "r1797556484-e85ff0bde96f4bb4", "cataloguePatch": "ob50"}
    }"#;
    let server =
        server_answering(ResponseTemplate::new(200).set_body_raw(body, "application/json")).await;
    let client = client_for(&server);

    let gods = client
        .gods(GodsOptions::default())
        .await
        .expect("gods should load")
        .data;

    assert_eq!(gods[0].id, "god_1001");
    assert_eq!(gods[0].name, "Gone");
    assert_eq!(gods[0].status, GodStatus::Removed);
    assert_eq!(gods[0].last_seen_patch.as_deref(), Some("ob49"));
    assert_eq!(gods[0].title, None);
    assert_eq!(gods[0].icon, None);
    assert!(gods[0].recommended_roles.is_empty());
}
