//! One god's matchups through the public client against a local mock server.
//!
//! `stats-god-matchups.god_18.rank-master` is a real, untrimmed
//! `GET /v1/stats/gods/god_18/matchups?rank=master` response recorded from
//! release `r1797556484-e85ff0bde96f4bb4`. The `ETag` and `Cache-Control`
//! values are the ones the real API sent with it.

use std::time::Duration;

use smitebrain_api::{
    Client, GodMatchupsOptions, MatchupOrder, Rank, Revalidated, Role, RoleFilter, StatsWindow,
};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const GOD_MATCHUPS: &str = include_str!(
    "fixtures/stats-god-matchups.god_18.rank-master.r1797556484-e85ff0bde96f4bb4.json"
);
/// The release the fixture was recorded from.
const RELEASE: &str = "r1797556484-e85ff0bde96f4bb4";
/// The `ETag` header the real API sent with the body, quotes included.
const GOD_MATCHUPS_ETAG: &str =
    "\"4651e85e1dcd00344f89b2771c11ad42d38b20dabc75f947108bdb15a8f97d53\"";
/// The `Cache-Control` header the real API sent with the body.
const CACHE_CONTROL: &str = "public, max-age=300";

const GOD_MATCHUPS_PATH: &str = "/v1/stats/gods/god_18/matchups";

fn client_for(server: &MockServer) -> Client {
    Client::builder().base_url(server.uri()).build()
}

/// A server that answers every GET with `body`, whatever the path, so that
/// tests can assert on the path the client chose.
async fn server_with(body: &str) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("ETag", GOD_MATCHUPS_ETAG)
                .insert_header("Cache-Control", CACHE_CONTROL)
                .set_body_raw(body, "application/json"),
        )
        .mount(&server)
        .await;
    server
}

/// A server that answers like the real API: `304` with no body when
/// `If-None-Match` carries the fixture's `ETag`, the full body otherwise.
async fn revalidating_server() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(GOD_MATCHUPS_PATH))
        .and(header("If-None-Match", GOD_MATCHUPS_ETAG))
        .respond_with(
            ResponseTemplate::new(304)
                .insert_header("ETag", GOD_MATCHUPS_ETAG)
                .insert_header("Cache-Control", CACHE_CONTROL),
        )
        .with_priority(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(GOD_MATCHUPS_PATH))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("ETag", GOD_MATCHUPS_ETAG)
                .insert_header("Cache-Control", CACHE_CONTROL)
                .set_body_raw(GOD_MATCHUPS, "application/json"),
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

/// The `If-None-Match` header of the only request the server received.
async fn only_if_none_match(server: &MockServer) -> Option<String> {
    let requests = server.received_requests().await.expect("recording is on");
    assert_eq!(requests.len(), 1);
    requests[0]
        .headers
        .get("if-none-match")
        .map(|value| value.to_str().expect("a text header").to_owned())
}

#[tokio::test]
async fn god_matchups_lists_typed_rows_against_the_gods_baseline() {
    let server = server_with(GOD_MATCHUPS).await;
    let client = client_for(&server);

    let matchups = client
        .god_matchups("god_18", Rank::Master, GodMatchupsOptions::default())
        .await
        .expect("matchups should load")
        .data;

    assert_eq!(matchups.god, "god_18");
    assert_eq!(matchups.baseline.games, 697);
    assert_eq!(matchups.baseline.wins, 331);
    assert_eq!(matchups.baseline.win_rate, Some(0.4749));

    // The API's default order is worst first: lowest upper bound first.
    let rows = &matchups.matchups;
    assert_eq!(rows.len(), 5);
    let opponents: Vec<&str> = rows.iter().map(|row| row.opponent.as_str()).collect();
    assert_eq!(opponents, ["god_87", "god_29", "god_72", "god_71", "god_1"]);

    let thor = &rows[0];
    assert_eq!((thor.games, thor.wins), (85, 32));
    assert_eq!(thor.win_rate, Some(0.3765));
    assert_eq!(thor.win_rate_lower_bound, Some(0.2809));
    assert_eq!(thor.win_rate_upper_bound, Some(0.4827));
    assert_eq!(thor.delta, Some(-0.0984));
    assert_eq!(thor.opponent_role, Some(Role::Jungle));

    assert_eq!(rows[2].opponent_role, Some(Role::Mid));
    assert_eq!(rows[3].opponent_role, Some(Role::Carry));

    let ymir = &rows[4];
    assert_eq!((ymir.games, ymir.wins), (65, 26));
    assert_eq!(ymir.win_rate, Some(0.4));
    assert_eq!(ymir.delta, Some(-0.0749));
    assert_eq!(ymir.opponent_role, Some(Role::Support));
}

#[tokio::test]
async fn god_matchups_describe_their_cohort_and_count_their_rows() {
    let server = server_with(GOD_MATCHUPS).await;
    let client = client_for(&server);

    let matchups = client
        .god_matchups("god_18", Rank::Master, GodMatchupsOptions::default())
        .await
        .expect("matchups should load")
        .data;

    assert_eq!(
        matchups.computed_at.as_deref(),
        Some("2026-12-18T01:14:44Z")
    );

    let sample = matchups.sample.expect("sample");
    assert_eq!(sample.matches, 29336);
    assert_eq!(sample.games, 150131);
    assert_eq!(sample.wins, 78511);
    assert_eq!(sample.win_rate, Some(0.5229));
    assert_eq!(sample.players_per_match, 5.107);

    let count = matchups.count.expect("count");
    assert_eq!((count.matched, count.returned), (33, 5));

    assert_eq!(matchups.names.len(), 6);
    assert_eq!(matchups.names["god_18"], "Achilles");
    assert_eq!(matchups.names["god_87"], "Thor");
    assert_eq!(matchups.names["god_72"], "Nu Wa");
}

#[tokio::test]
async fn god_matchups_response_carries_release_etag_and_cache_lifetime() {
    let server = server_with(GOD_MATCHUPS).await;
    let client = client_for(&server);

    let response = client
        .god_matchups("god_18", Rank::Master, GodMatchupsOptions::default())
        .await
        .expect("matchups should load");

    assert_eq!(response.release, RELEASE);
    assert_eq!(response.etag.as_deref(), Some(GOD_MATCHUPS_ETAG));
    assert_eq!(response.cache_lifetime, Some(Duration::from_secs(300)));
}

#[tokio::test]
async fn god_matchups_with_default_options_sends_only_the_required_rank() {
    let server = server_with(GOD_MATCHUPS).await;
    let client = client_for(&server);

    client
        .god_matchups("god_18", Rank::Master, GodMatchupsOptions::default())
        .await
        .expect("matchups should load");

    let (path, query) = only_request(&server).await;
    assert_eq!(path, GOD_MATCHUPS_PATH);
    assert_eq!(query.as_deref(), Some("rank=master"));
}

#[tokio::test]
async fn god_matchups_sends_every_option_with_the_value_the_api_documents() {
    let server = server_with(GOD_MATCHUPS).await;
    let client = client_for(&server);
    let options = GodMatchupsOptions::new()
        .role(Role::Solo)
        .window(StatsWindow::Days14)
        .opponent("god_87")
        .opponent_role(Role::Jungle)
        .min_games(50)
        .limit(25)
        .order(MatchupOrder::Best)
        .release(RELEASE);

    client
        .god_matchups("god_18", Rank::Demigod, options)
        .await
        .expect("matchups should load");

    let (path, query) = only_request(&server).await;
    assert_eq!(path, GOD_MATCHUPS_PATH);
    assert_eq!(
        query.as_deref(),
        Some(
            "rank=demigod&role=solo&window=14d&opponent=god_87&opponentRole=jungle&minGames=50\
             &limit=25&order=best&release=r1797556484-e85ff0bde96f4bb4"
        )
    );
}

#[tokio::test]
async fn god_matchups_can_be_ordered_worst_first_best_first_or_most_played_first() {
    for (order, value) in [
        (MatchupOrder::Worst, "worst"),
        (MatchupOrder::Best, "best"),
        (MatchupOrder::MostPlayed, "most-played"),
    ] {
        assert_eq!(order.as_str(), value);
        let server = server_with(GOD_MATCHUPS).await;
        let client = client_for(&server);

        client
            .god_matchups(
                "god_18",
                Rank::Obsidian,
                GodMatchupsOptions::new().order(order),
            )
            .await
            .expect("matchups should load");

        let (_, query) = only_request(&server).await;
        assert_eq!(query, Some(format!("rank=obsidian&order={value}")));
    }
}

#[tokio::test]
async fn god_matchups_can_ask_for_the_gods_main_role_and_an_opponent_by_name() {
    let server = server_with(GOD_MATCHUPS).await;
    let client = client_for(&server);
    let options = GodMatchupsOptions::new()
        .role(RoleFilter::Main)
        .opponent("Nu Wa & co")
        .min_games(0);

    client
        .god_matchups("god_18", Rank::Master, options)
        .await
        .expect("matchups should load");

    let (_, query) = only_request(&server).await;
    assert_eq!(
        query.as_deref(),
        Some("rank=master&role=main&opponent=Nu+Wa+%26+co&minGames=0")
    );
}

#[tokio::test]
async fn god_matchups_puts_a_name_in_the_path_as_one_encoded_segment() {
    let server = server_with(GOD_MATCHUPS).await;
    let client = client_for(&server);

    client
        .god_matchups("Hua Mulan/?", Rank::Master, GodMatchupsOptions::default())
        .await
        .expect("matchups should load");

    let (path, query) = only_request(&server).await;
    assert_eq!(path, "/v1/stats/gods/Hua%20Mulan%2F%3F/matchups");
    assert_eq!(query.as_deref(), Some("rank=master"));
}

#[tokio::test]
async fn god_matchups_sends_a_prior_etag_and_reports_not_modified() {
    let server = revalidating_server().await;
    let client = client_for(&server);

    let outcome = client
        .god_matchups("god_18", Rank::Master, GodMatchupsOptions::default())
        .if_none_match(GOD_MATCHUPS_ETAG)
        .await
        .expect("a 304 is not an error");

    let Revalidated::NotModified(not_modified) = outcome else {
        panic!("expected not modified, got {outcome:?}");
    };
    assert_eq!(not_modified.etag.as_deref(), Some(GOD_MATCHUPS_ETAG));
    assert_eq!(not_modified.cache_lifetime, Some(Duration::from_secs(300)));
    assert_eq!(
        only_if_none_match(&server).await.as_deref(),
        Some(GOD_MATCHUPS_ETAG)
    );
    let (path, query) = only_request(&server).await;
    assert_eq!(path, GOD_MATCHUPS_PATH);
    assert_eq!(query.as_deref(), Some("rank=master"));
}

#[tokio::test]
async fn god_matchups_with_a_stale_etag_returns_fresh_data() {
    let server = revalidating_server().await;
    let client = client_for(&server);

    let outcome = client
        .god_matchups("god_18", Rank::Master, GodMatchupsOptions::default())
        .if_none_match("\"stale\"")
        .await
        .expect("matchups should load");

    let Revalidated::Fresh(response) = outcome else {
        panic!("expected fresh data, got {outcome:?}");
    };
    assert_eq!(response.data.god, "god_18");
    assert_eq!(response.etag.as_deref(), Some(GOD_MATCHUPS_ETAG));
    assert_eq!(
        only_if_none_match(&server).await.as_deref(),
        Some("\"stale\"")
    );
}

/// Hand-written body, not a recording: fields and enum values the API might
/// add later must not break decoding. It also has the nulls the recording
/// lacks: a god without games (a baseline and a requested pair with zero
/// counts and null rates) and an opponent with no known role.
#[tokio::test]
async fn god_matchups_tolerate_unknown_fields_unknown_enum_values_and_nulls() {
    let body = r#"{
        "data": {
            "god": "god_1000",
            "baseline": {"games": 0, "wins": 0, "winRate": null, "aBaselineFieldFromTheFuture": 1},
            "matchups": [{
                "opponent": "god_1001", "games": 0, "wins": 0, "winRate": null,
                "winRateLowerBound": null, "winRateUpperBound": null, "delta": null,
                "opponentRole": null, "aMatchupFieldFromTheFuture": []
            }, {
                "opponent": "god_1002", "games": 40, "wins": 10, "winRate": 0.25,
                "winRateLowerBound": 0.1419, "winRateUpperBound": 0.4019, "delta": -0.25,
                "opponentRole": "roamer"
            }],
            "aDataFieldFromTheFuture": {}
        },
        "meta": {
            "notes": [{"code": "a_note_from_the_future", "message": "?"}],
            "release": "r1-test",
            "computedAt": "2027-01-01T00:00:00Z",
            "scope": {"rank": {"id": "deity", "minSr": 6000}, "role": null, "opponentRole": "roamer"},
            "sample": {"matches": 0, "games": 0, "wins": 0, "winRate": null, "playersPerMatch": 0},
            "count": {"matched": 2, "returned": 2, "aCountFieldFromTheFuture": 0},
            "names": {"god_1000": "Newcomer"},
            "aMetaFieldFromTheFuture": true
        }
    }"#;
    let server = server_with(body).await;
    let client = client_for(&server);

    let response = client
        .god_matchups("god_1000", Rank::Master, GodMatchupsOptions::default())
        .await
        .expect("unknown fields and values should not break decoding");

    assert_eq!(response.release, "r1-test");
    let matchups = response.data;
    assert_eq!(matchups.god, "god_1000");
    assert_eq!((matchups.baseline.games, matchups.baseline.wins), (0, 0));
    assert_eq!(matchups.baseline.win_rate, None);

    let empty = &matchups.matchups[0];
    assert_eq!(empty.opponent, "god_1001");
    assert_eq!(empty.win_rate, None);
    assert_eq!(empty.win_rate_lower_bound, None);
    assert_eq!(empty.win_rate_upper_bound, None);
    assert_eq!(empty.delta, None);
    assert_eq!(empty.opponent_role, None);

    assert_eq!(
        matchups.matchups[1].opponent_role,
        Some(Role::Unknown("roamer".to_owned()))
    );
    assert_eq!(matchups.sample.expect("sample").win_rate, None);
    assert_eq!(matchups.count.expect("count").matched, 2);
    assert_eq!(matchups.names["god_1000"], "Newcomer");
}

/// Hand-written body, not a recording: a `meta` with nothing but the
/// release still decodes, with the extra fields empty.
#[tokio::test]
async fn god_matchups_decode_without_the_optional_meta_fields() {
    let body = r#"{
        "data": {"god": "god_5", "baseline": {"games": 3, "wins": 1, "winRate": 0.3333}, "matchups": []},
        "meta": {"release": "r1-test"}
    }"#;
    let server = server_with(body).await;
    let client = client_for(&server);

    let matchups = client
        .god_matchups("god_5", Rank::Master, GodMatchupsOptions::default())
        .await
        .expect("a bare meta should decode")
        .data;

    assert!(matchups.matchups.is_empty());
    assert_eq!(matchups.baseline.win_rate, Some(0.3333));
    assert_eq!(matchups.computed_at, None);
    assert!(matchups.sample.is_none());
    assert!(matchups.count.is_none());
    assert!(matchups.names.is_empty());
}
