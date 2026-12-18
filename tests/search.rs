//! Catalogue search and the name index through the public client against a
//! local mock server.
//!
//! The fixtures are real, untrimmed responses recorded from release
//! `r1797556484-e85ff0bde96f4bb4`: `GET /v1/search?q=ach` (one match),
//! `GET /v1/search?q=blood` (items, a starter upgrade and an aspect),
//! `GET /v1/search?q=zzqxjvkwpy` (no match) and `GET /v1/names`. The `ETag`
//! and `Cache-Control` values are the ones the real API sent with them.

use std::time::Duration;

use smitebrain_api::{
    Client, MatchedOn, NameEntry, NamesOptions, Revalidated, SearchNoteCode, SearchOptions,
    SearchType, SuggestionType,
};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const SEARCH_ACH: &str = include_str!("fixtures/search.q-ach.r1797556484-e85ff0bde96f4bb4.json");
const SEARCH_BLOOD: &str =
    include_str!("fixtures/search.q-blood.r1797556484-e85ff0bde96f4bb4.json");
const SEARCH_NO_MATCH: &str =
    include_str!("fixtures/search.q-zzqxjvkwpy.r1797556484-e85ff0bde96f4bb4.json");
const NAMES: &str = include_str!("fixtures/names.r1797556484-e85ff0bde96f4bb4.json");
/// The release the fixtures were recorded from.
const RELEASE: &str = "r1797556484-e85ff0bde96f4bb4";
/// The `ETag` headers the real API sent with each fixture, quotes included.
const SEARCH_ACH_ETAG: &str =
    "\"534ca453f70718cd85463103258cdb15f77710d099bce1597e60bd3e6296bcbf\"";
const SEARCH_BLOOD_ETAG: &str =
    "\"84ff7f83b5e52a547dd38199eb18596f3a8fb6fd560df693149e3c640ab4a176\"";
const SEARCH_NO_MATCH_ETAG: &str =
    "\"0d3727b86bf4a897c606853b1657fa30986867c6020b0a108cc8971827e51416\"";
const NAMES_ETAG: &str = "\"c21314e51f88d727883cd7b2dad7fac010cb7675ff18d4917ae6867d7e8c7192\"";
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

async fn server_with_search() -> MockServer {
    server_with("/v1/search", SEARCH_ACH_ETAG, SEARCH_ACH).await
}

async fn server_with_names() -> MockServer {
    server_with("/v1/names", NAMES_ETAG, NAMES).await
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

#[tokio::test]
async fn search_returns_each_match_with_its_id_kind_and_how_it_matched() {
    let server = server_with_search().await;
    let client = client_for(&server);

    let results = client
        .search("ach", SearchOptions::default())
        .await
        .expect("the search should load")
        .data;

    assert_eq!(results.matches.len(), 1);
    let achilles = &results.matches[0];
    assert_eq!(achilles.id, "god_18");
    assert_eq!(achilles.slug, "achilles");
    assert_eq!(achilles.name, "Achilles");
    assert_eq!(achilles.kind, SuggestionType::God);
    assert_eq!(achilles.matched_on, MatchedOn::Name);
    assert_eq!(achilles.god, None);
    assert_eq!(achilles.tier, None);
    assert_eq!(achilles.upgrade_of, None);
    assert_eq!(achilles.excerpt, None);

    let count = results.count.expect("count");
    assert_eq!(count.matched, 1);
    assert_eq!(count.returned, 1);
    assert_eq!(results.names.len(), 1);
    assert_eq!(results.names["god_18"], "Achilles");
    assert!(results.notes.is_empty());
}

#[tokio::test]
async fn search_returns_item_starter_and_aspect_matches_with_tier_upgrade_owner_and_excerpt() {
    let server = server_with("/v1/search", SEARCH_BLOOD_ETAG, SEARCH_BLOOD).await;
    let client = client_for(&server);

    let response = client
        .search("blood", SearchOptions::default())
        .await
        .expect("the search should load");

    let (path, query, _) = only_request(&server).await;
    assert_eq!(path, "/v1/search");
    assert_eq!(query.as_deref(), Some("q=blood"));
    assert_eq!(response.release, RELEASE);
    assert_eq!(response.etag.as_deref(), Some(SEARCH_BLOOD_ETAG));

    let results = response.data;
    assert_eq!(results.matches.len(), 4);

    let book = &results.matches[0];
    assert_eq!(book.id, "item_10");
    assert_eq!(book.slug, "blood-bound-book");
    assert_eq!(book.name, "Blood-Bound Book");
    assert_eq!(book.kind, SuggestionType::Item);
    assert_eq!(book.matched_on, MatchedOn::Name);
    assert_eq!(book.tier, Some(3));
    assert_eq!(book.god, None);
    assert_eq!(book.upgrade_of, None);
    assert_eq!(book.excerpt, None);

    let shroud = &results.matches[1];
    assert_eq!(shroud.id, "item_194");
    assert_eq!(shroud.slug, "blood-soaked-shroud");
    assert_eq!(shroud.name, "Blood-soaked Shroud");
    assert_eq!(shroud.kind, SuggestionType::Starter);
    assert_eq!(shroud.matched_on, MatchedOn::Name);
    assert_eq!(shroud.tier, None);
    assert_eq!(shroud.god, None);
    assert_eq!(shroud.upgrade_of.as_deref(), Some("item_193"));
    assert_eq!(shroud.excerpt, None);

    let bloodforge = &results.matches[2];
    assert_eq!(bloodforge.id, "item_11");
    assert_eq!(bloodforge.slug, "bloodforge");
    assert_eq!(bloodforge.name, "Bloodforge");
    assert_eq!(bloodforge.kind, SuggestionType::Item);
    assert_eq!(bloodforge.matched_on, MatchedOn::Name);
    assert_eq!(bloodforge.tier, Some(3));
    assert_eq!(bloodforge.god, None);
    assert_eq!(bloodforge.upgrade_of, None);
    assert_eq!(bloodforge.excerpt, None);

    let rage = &results.matches[3];
    assert_eq!(rage.id, "aspect_15");
    assert_eq!(rage.slug, "aspect-of-rage");
    assert_eq!(rage.name, "Aspect of Rage");
    assert_eq!(rage.kind, SuggestionType::Aspect);
    assert_eq!(rage.matched_on, MatchedOn::Effect);
    assert_eq!(rage.tier, None);
    assert_eq!(rage.god.as_deref(), Some("god_93"));
    assert_eq!(rage.upgrade_of, None);
    assert_eq!(
        rage.excerpt.as_deref(),
        Some(
            "Basic attacks while Bloodrage is active no longer provide bonus Protections or \
             Attack Speed but instead your non-ultimate and non-passive..."
        )
    );

    let count = results.count.expect("count");
    assert_eq!(count.matched, 4);
    assert_eq!(count.returned, 4);
    assert_eq!(results.names.len(), 6);
    assert_eq!(results.names["item_10"], "Blood-Bound Book");
    assert_eq!(results.names["item_194"], "Blood-soaked Shroud");
    assert_eq!(results.names["item_193"], "Vampiric Shroud");
    assert_eq!(results.names["item_11"], "Bloodforge");
    assert_eq!(results.names["aspect_15"], "Aspect of Rage");
    assert_eq!(results.names["god_93"], "Mordred");
    assert!(results.notes.is_empty());
}

#[tokio::test]
async fn search_response_carries_release_etag_and_cache_lifetime() {
    let server = server_with_search().await;
    let client = client_for(&server);

    let response = client
        .search("ach", SearchOptions::default())
        .await
        .expect("the search should load");

    assert_eq!(response.release, RELEASE);
    assert_eq!(response.etag.as_deref(), Some(SEARCH_ACH_ETAG));
    assert_eq!(response.cache_lifetime, Some(Duration::from_secs(300)));
}

#[tokio::test]
async fn a_search_with_no_matches_is_an_empty_result_with_a_note() {
    let server = server_with("/v1/search", SEARCH_NO_MATCH_ETAG, SEARCH_NO_MATCH).await;
    let client = client_for(&server);

    let response = client
        .search("zzqxjvkwpy", SearchOptions::default())
        .await
        .expect("no match is not an error");

    assert_eq!(response.release, RELEASE);
    assert_eq!(response.etag.as_deref(), Some(SEARCH_NO_MATCH_ETAG));
    let results = response.data;
    assert!(results.matches.is_empty());
    let count = results.count.expect("count");
    assert_eq!(count.matched, 0);
    assert_eq!(count.returned, 0);
    assert!(results.names.is_empty());
    assert_eq!(results.notes.len(), 1);
    assert_eq!(results.notes[0].code, SearchNoteCode::NoRows);
    assert_eq!(
        results.notes[0].message,
        "Nothing matches \"zzqxjvkwpy\". Search takes a name or effect words, not a question."
    );
}

#[tokio::test]
async fn default_options_send_only_the_query_text() {
    let server = server_with_search().await;
    let client = client_for(&server);

    client
        .search("ach", SearchOptions::default())
        .await
        .expect("the search should load");

    assert_eq!(
        only_request(&server).await,
        ("/v1/search".to_owned(), Some("q=ach".to_owned()), None)
    );
}

#[tokio::test]
async fn every_option_is_sent_with_the_value_the_api_documents() {
    let server = server_with_search().await;
    let client = client_for(&server);
    let options = SearchOptions::new()
        .types([SearchType::Item, SearchType::Relic])
        .limit(5)
        .release(RELEASE);

    client
        .search("ach", options)
        .await
        .expect("the search should load");

    // The kinds are one comma-separated value; the comma is percent-encoded.
    let (path, query, _) = only_request(&server).await;
    assert_eq!(path, "/v1/search");
    assert_eq!(
        query.as_deref(),
        Some("q=ach&type=item%2Crelic&limit=5&release=r1797556484-e85ff0bde96f4bb4")
    );
}

#[tokio::test]
async fn each_kind_is_sent_as_the_value_the_api_documents() {
    let server = server_with_search().await;
    let client = client_for(&server);
    let every_kind = [
        SearchType::God,
        SearchType::Item,
        SearchType::Starter,
        SearchType::Relic,
        SearchType::Curio,
        SearchType::Consumable,
        SearchType::GodItem,
        SearchType::Aspect,
    ];

    client
        .search("ach", SearchOptions::new().types(every_kind))
        .await
        .expect("the search should load");

    let requests = server.received_requests().await.expect("recording is on");
    let pairs: Vec<(String, String)> = requests[0].url.query_pairs().into_owned().collect();
    assert_eq!(
        pairs,
        [
            ("q".to_owned(), "ach".to_owned()),
            (
                "type".to_owned(),
                "god,item,starter,relic,curio,consumable,god-item,aspect".to_owned()
            ),
        ]
    );
}

#[tokio::test]
async fn an_empty_list_of_kinds_is_not_sent() {
    let server = server_with_search().await;
    let client = client_for(&server);

    client
        .search("ach", SearchOptions::new().types([]))
        .await
        .expect("the search should load");

    let (_, query, _) = only_request(&server).await;
    assert_eq!(query.as_deref(), Some("q=ach"));
}

/// The body is the recorded search, served for whatever is asked: the test
/// is about how the client encodes the query text.
#[tokio::test]
async fn query_text_is_percent_encoded_into_one_parameter() {
    let server = server_with_search().await;
    let client = client_for(&server);
    let text = "Genie's Lamp & more=100%?#+";

    client
        .search(text, SearchOptions::new().limit(3))
        .await
        .expect("the search should load");

    let requests = server.received_requests().await.expect("recording is on");
    assert_eq!(requests.len(), 1);
    let url = &requests[0].url;
    assert_eq!(url.path(), "/v1/search");
    assert_eq!(
        url.query(),
        Some("q=Genie%27s+Lamp+%26+more%3D100%25%3F%23%2B&limit=3")
    );
    let pairs: Vec<(String, String)> = url.query_pairs().into_owned().collect();
    assert_eq!(
        pairs,
        [
            ("q".to_owned(), text.to_owned()),
            ("limit".to_owned(), "3".to_owned())
        ]
    );
}

#[tokio::test]
async fn search_sends_the_prior_etag_and_reports_not_modified() {
    let server = server_with_search().await;
    let client = client_for(&server);

    let outcome = client
        .search("ach", SearchOptions::default())
        .if_none_match(SEARCH_ACH_ETAG)
        .await
        .expect("a 304 is not an error");

    assert_eq!(
        only_request(&server).await,
        (
            "/v1/search".to_owned(),
            Some("q=ach".to_owned()),
            Some(SEARCH_ACH_ETAG.to_owned())
        )
    );
    let Revalidated::NotModified(not_modified) = outcome else {
        panic!("expected not modified, got {outcome:?}");
    };
    assert_eq!(not_modified.etag.as_deref(), Some(SEARCH_ACH_ETAG));
    assert_eq!(not_modified.cache_lifetime, Some(Duration::from_secs(300)));
}

#[tokio::test]
async fn search_with_a_stale_etag_returns_fresh_data_and_the_new_etag() {
    let server = server_with_search().await;
    let client = client_for(&server);

    let outcome = client
        .search("ach", SearchOptions::default())
        .if_none_match(NAMES_ETAG)
        .await
        .expect("the search should load");

    let Revalidated::Fresh(response) = outcome else {
        panic!("expected fresh data, got {outcome:?}");
    };
    assert_eq!(response.etag.as_deref(), Some(SEARCH_ACH_ETAG));
    assert_eq!(response.release, RELEASE);
    assert_eq!(response.data.matches[0].id, "god_18");
}

/// Hand-written body, not a recording: the recorded searches found only a
/// god by name. This follows the API's documented shape for items found by
/// effect text or spelling and for aspects, with fields, enum values and
/// nulls the API might send later, none of which may break decoding.
#[tokio::test]
async fn item_and_aspect_matches_unknown_fields_and_unknown_enum_values_are_tolerated() {
    let body = r#"{
        "data": [
            {
                "id": "item_300", "slug": "divine-ruin", "name": "Divine Ruin",
                "type": "item", "matchedOn": "effect", "tier": 3,
                "excerpt": "Applies 40% anti heal for 5s"
            },
            {
                "id": "item_301", "slug": "greater-beads", "name": "Greater Beads",
                "type": "relic", "matchedOn": "spelling", "tier": null,
                "upgradeOf": "item_46", "aFieldFromTheFuture": [1, 2]
            },
            {
                "id": "aspect_1", "slug": "aspect-of-pride", "name": "Aspect of Pride",
                "type": "aspect", "god": "god_3", "matchedOn": "initials"
            },
            {
                "id": "aspect_900", "slug": "orphan", "name": "Orphan",
                "type": "aspect", "god": null, "matchedOn": "name",
                "upgradeOf": null, "excerpt": null
            },
            {
                "id": "skin_7", "slug": "future", "name": "Future",
                "type": "skin", "matchedOn": "lore"
            }
        ],
        "meta": {
            "notes": [
                {"code": "did_you_mean", "message": "Try again.", "suggest": {"minGames": 0}}
            ],
            "release": "r1797556484-e85ff0bde96f4bb4", "cataloguePatch": "ob50",
            "names": {"god_3": "Anhur"}, "count": null, "anotherNewField": true
        },
        "aNewTopLevelField": 1
    }"#;
    let server = server_answering_anything(body).await;

    let response = client_for(&server)
        .search("anti heal", SearchOptions::default())
        .await
        .expect("the search should load");

    assert_eq!(response.release, RELEASE);
    assert_eq!(response.etag, None);
    assert_eq!(response.cache_lifetime, None);
    let results = response.data;
    assert_eq!(results.matches.len(), 5);

    let by_effect = &results.matches[0];
    assert_eq!(by_effect.kind, SuggestionType::Item);
    assert_eq!(by_effect.matched_on, MatchedOn::Effect);
    assert_eq!(by_effect.tier, Some(3));
    assert_eq!(by_effect.upgrade_of, None);
    assert_eq!(
        by_effect.excerpt.as_deref(),
        Some("Applies 40% anti heal for 5s")
    );

    let upgrade = &results.matches[1];
    assert_eq!(upgrade.kind, SuggestionType::Relic);
    assert_eq!(upgrade.matched_on, MatchedOn::Spelling);
    assert_eq!(upgrade.tier, None);
    assert_eq!(upgrade.upgrade_of.as_deref(), Some("item_46"));

    let aspect = &results.matches[2];
    assert_eq!(aspect.kind, SuggestionType::Aspect);
    assert_eq!(aspect.matched_on, MatchedOn::Initials);
    assert_eq!(aspect.god.as_deref(), Some("god_3"));

    let orphan = &results.matches[3];
    assert_eq!(orphan.god, None);
    assert_eq!(orphan.upgrade_of, None);
    assert_eq!(orphan.excerpt, None);

    let future = &results.matches[4];
    assert_eq!(future.kind, SuggestionType::Unknown("skin".to_owned()));
    assert_eq!(future.matched_on, MatchedOn::Unknown("lore".to_owned()));

    assert_eq!(results.count, None);
    assert_eq!(results.names["god_3"], "Anhur");
    assert_eq!(
        results.notes[0].code,
        SearchNoteCode::Unknown("did_you_mean".to_owned())
    );
    assert_eq!(results.notes[0].message, "Try again.");
}

/// How many rows of `names` are of `kind`.
fn count_of(names: &[NameEntry], kind: &SuggestionType) -> usize {
    names.iter().filter(|entry| &entry.kind == kind).count()
}

#[tokio::test]
async fn names_lists_every_god_item_and_aspect_with_its_id_slug_and_kind() {
    let server = server_with_names().await;
    let client = client_for(&server);

    let names = client
        .names(NamesOptions::default())
        .await
        .expect("the names should load")
        .data;

    assert_eq!(names.len(), 449);
    assert_eq!(count_of(&names, &SuggestionType::God), 98);
    assert_eq!(count_of(&names, &SuggestionType::Item), 210);
    assert_eq!(count_of(&names, &SuggestionType::Starter), 26);
    assert_eq!(count_of(&names, &SuggestionType::Relic), 6);
    assert_eq!(count_of(&names, &SuggestionType::Curio), 5);
    assert_eq!(count_of(&names, &SuggestionType::Consumable), 11);
    assert_eq!(count_of(&names, &SuggestionType::GodItem), 8);
    assert_eq!(count_of(&names, &SuggestionType::Aspect), 85);

    let ymir = &names[0];
    assert_eq!(ymir.id, "god_1");
    assert_eq!(ymir.slug, "ymir");
    assert_eq!(ymir.name, "Ymir");
    assert_eq!(ymir.kind, SuggestionType::God);
    assert_eq!(ymir.god, None);

    let lamp = &names[97];
    assert_eq!(lamp.id, "item_1");
    assert_eq!(lamp.slug, "genies-lamp");
    assert_eq!(lamp.name, "Genie's Lamp");
    assert_eq!(lamp.kind, SuggestionType::Item);
    assert_eq!(lamp.god, None);

    let god_item = &names[294];
    assert_eq!(god_item.id, "item_198");
    assert_eq!(god_item.name, "Alternator Mod");
    assert_eq!(god_item.kind, SuggestionType::GodItem);

    let aspect = &names[363];
    assert_eq!(aspect.id, "aspect_1");
    assert_eq!(aspect.slug, "aspect-of-pride");
    assert_eq!(aspect.name, "Aspect of Pride");
    assert_eq!(aspect.kind, SuggestionType::Aspect);
    assert_eq!(aspect.god.as_deref(), Some("god_3"));

    let last = &names[448];
    assert_eq!(last.id, "god_98");
    assert_eq!(last.name, "Maman Brigitte");
}

#[tokio::test]
async fn names_response_carries_release_etag_and_cache_lifetime() {
    let server = server_with_names().await;
    let client = client_for(&server);

    let response = client
        .names(NamesOptions::default())
        .await
        .expect("the names should load");

    assert_eq!(response.release, RELEASE);
    assert_eq!(response.etag.as_deref(), Some(NAMES_ETAG));
    assert_eq!(response.cache_lifetime, Some(Duration::from_secs(300)));
}

#[tokio::test]
async fn names_is_requested_from_v1_names_with_no_query_string() {
    let server = server_with_names().await;
    let client = client_for(&server);

    client
        .names(NamesOptions::default())
        .await
        .expect("the names should load");

    assert_eq!(
        only_request(&server).await,
        ("/v1/names".to_owned(), None, None)
    );
}

#[tokio::test]
async fn names_sends_a_pinned_release_as_the_release_parameter() {
    let server = server_with_names().await;
    let client = client_for(&server);

    client
        .names(NamesOptions::new().release(RELEASE))
        .await
        .expect("the names should load");

    let (path, query, _) = only_request(&server).await;
    assert_eq!(path, "/v1/names");
    assert_eq!(
        query.as_deref(),
        Some("release=r1797556484-e85ff0bde96f4bb4")
    );
}

#[tokio::test]
async fn names_sends_the_prior_etag_and_reports_not_modified() {
    let server = server_with_names().await;
    let client = client_for(&server);

    let outcome = client
        .names(NamesOptions::default())
        .if_none_match(NAMES_ETAG)
        .await
        .expect("a 304 is not an error");

    assert_eq!(
        only_request(&server).await,
        ("/v1/names".to_owned(), None, Some(NAMES_ETAG.to_owned()))
    );
    let Revalidated::NotModified(not_modified) = outcome else {
        panic!("expected not modified, got {outcome:?}");
    };
    assert_eq!(not_modified.etag.as_deref(), Some(NAMES_ETAG));
    assert_eq!(not_modified.cache_lifetime, Some(Duration::from_secs(300)));
}

#[tokio::test]
async fn names_with_a_stale_etag_returns_fresh_data_and_the_new_etag() {
    let server = server_with_names().await;
    let client = client_for(&server);

    let outcome = client
        .names(NamesOptions::default())
        .if_none_match(SEARCH_ACH_ETAG)
        .await
        .expect("the names should load");

    let Revalidated::Fresh(response) = outcome else {
        panic!("expected fresh data, got {outcome:?}");
    };
    assert_eq!(response.etag.as_deref(), Some(NAMES_ETAG));
    assert_eq!(response.release, RELEASE);
    assert_eq!(response.data.len(), 449);
}

/// Hand-written body, not a recording: every aspect in the recorded release
/// names its god, but the API documents that the owner can be null, and
/// fields and kinds it might add later must not break decoding.
#[tokio::test]
async fn names_tolerate_a_null_owner_unknown_fields_and_unknown_kinds() {
    let body = r#"{
        "data": [
            {
                "id": "aspect_900", "slug": "orphan", "name": "Orphan",
                "type": "aspect", "god": null
            },
            {
                "id": "skin_7", "slug": "future", "name": "Future",
                "type": "skin", "aFieldFromTheFuture": {"nested": true}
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
        .names(NamesOptions::default())
        .await
        .expect("the names should load");

    assert_eq!(response.release, RELEASE);
    let names = response.data;
    assert_eq!(names.len(), 2);
    assert_eq!(names[0].kind, SuggestionType::Aspect);
    assert_eq!(names[0].god, None);
    assert_eq!(names[1].id, "skin_7");
    assert_eq!(names[1].kind, SuggestionType::Unknown("skin".to_owned()));
}

#[test]
fn public_types_round_trip_through_serde() {
    let options = SearchOptions::new().types([SearchType::GodItem]).limit(5);
    let json = serde_json::to_string(&options).expect("options serialize");
    assert_eq!(json, r#"{"types":["god-item"],"limit":5}"#);
    let back: SearchOptions = serde_json::from_str(&json).expect("options deserialize");
    assert_eq!(back, options);

    let entry: NameEntry = serde_json::from_str(
        r#"{"id":"item_198","slug":"alternator-mod","name":"Alternator Mod","type":"god-item"}"#,
    )
    .expect("an entry deserializes");
    let json = serde_json::to_value(&entry).expect("an entry serializes");
    assert_eq!(json["type"], "god-item");
    assert_eq!(
        serde_json::from_value::<NameEntry>(json).expect("round trip"),
        entry
    );
}
