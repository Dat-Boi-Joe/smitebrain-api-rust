//! Counter-picks (the best picks against named opponents) through the
//! public client against a local mock server.
//!
//! Both success fixtures are real, untrimmed responses recorded from release
//! `r1797556484-e85ff0bde96f4bb4`:
//! `stats-matchups.opponent-god_18.rank-master.role-mid` is
//! `GET /v1/stats/matchups?opponent=god_18&rank=master&role=mid`, and
//! `stats-matchups.opponent-god_18-god_76-god_82.rank-master.role-mid` is
//! `GET /v1/stats/matchups?rank=master&role=mid&opponent=god_18%2Cgod_76%2Cgod_82`,
//! which is how this client writes a list of opponents.
//! `error.matchups-missing-role` is the real 400 answer to
//! `GET /v1/stats/matchups?opponent=god_18&rank=master`.
//!
//! The `ETag` and `Cache-Control` values are the ones the real API sent with
//! each body.

use std::time::Duration;

use smitebrain_api::{
    Client, CounterPickOptions, CounterPickOrder, Error, ErrorCode, InvalidParamReason, Opponents,
    OpponentsError, Rank, Revalidated, Role, StatsWindow,
};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const ONE_OPPONENT: &str = include_str!(
    "fixtures/stats-matchups.opponent-god_18.rank-master.role-mid.r1797556484-e85ff0bde96f4bb4.json"
);
const THREE_OPPONENTS: &str = include_str!(
    "fixtures/stats-matchups.opponent-god_18-god_76-god_82.rank-master.role-mid.r1797556484-e85ff0bde96f4bb4.json"
);
const MISSING_ROLE: &str = include_str!("fixtures/error.matchups-missing-role.json");
/// The release the fixtures were recorded from.
const RELEASE: &str = "r1797556484-e85ff0bde96f4bb4";
/// The `ETag` headers the real API sent with each body, quotes included.
const ONE_OPPONENT_ETAG: &str =
    "\"9768932d34290e1c10b173cf8d4a8c874fbd460ccb7fb26e04acd16e04159339\"";
const THREE_OPPONENTS_ETAG: &str =
    "\"76de78b828190de067ecdec9e1a78828910d31b4724377d5a43cbb0a1541d458\"";
/// The `Cache-Control` header the real API sent with both bodies.
const CACHE_CONTROL: &str = "public, max-age=300";

const PICKS_PATH: &str = "/v1/stats/matchups";

/// Achilles alone, as the one-opponent fixture was asked for.
fn achilles() -> Opponents {
    Opponents::new(["god_18"]).expect("one opponent is allowed")
}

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

/// The path and query string of the only request the server received.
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
async fn counter_picks_ranks_picks_against_one_opponent_with_win_rate_and_sample_size() {
    let server = server_with(ONE_OPPONENT_ETAG, ONE_OPPONENT).await;
    let client = client_for(&server);

    let response = client
        .counter_picks(
            Rank::Master,
            Role::Mid,
            achilles(),
            CounterPickOptions::default(),
        )
        .await
        .expect("counter-picks should load");

    let picks = &response.data.picks;
    assert_eq!(picks.len(), 10);

    // The best pick comes first.
    let best = &picks[0];
    assert_eq!(best.god, "god_76");
    assert_eq!(best.games, 2266);
    assert_eq!(best.wins, 1171);
    assert_eq!(best.win_rate, Some(0.5168));
    assert_eq!(best.win_rate_lower_bound, Some(0.4962));
    assert_eq!(best.win_rate_upper_bound, Some(0.5373));
    assert_eq!(best.against.games, 49);
    assert_eq!(best.against.wins, 34);
    assert_eq!(best.against.win_rate, Some(0.6939));
    assert_eq!(best.against.win_rate_lower_bound, Some(0.5547));
    assert_eq!(best.against.win_rate_upper_bound, Some(0.8048));
    assert_eq!(best.against.delta, Some(0.1771));
    assert_eq!(best.matchups.len(), 1);
    assert_eq!(best.matchups[0].opponent, "god_18");
    assert_eq!(best.matchups[0].games, 49);
    assert_eq!(best.matchups[0].wins, 34);
    assert_eq!(best.matchups[0].win_rate, Some(0.6939));
    assert_eq!(best.matchups[0].delta, Some(0.1771));
    assert_eq!(best.matchups[0].opponent_role, None);

    // Ranked by the lower bound of the win rate against the opponent.
    let lower_bounds: Vec<f64> = picks
        .iter()
        .map(|pick| pick.against.win_rate_lower_bound.expect("a lower bound"))
        .collect();
    assert!(lower_bounds.windows(2).all(|pair| pair[0] >= pair[1]));

    let worst = &picks[9];
    assert_eq!(worst.god, "god_64");
    assert_eq!(worst.against.games, 53);
    assert_eq!(worst.against.win_rate, Some(0.434));
    assert_eq!(worst.against.delta, Some(-0.0366));
}

#[tokio::test]
async fn counter_picks_against_several_opponents_show_each_matchup_and_the_smallest() {
    let server = server_with(THREE_OPPONENTS_ETAG, THREE_OPPONENTS).await;
    let client = client_for(&server);
    let opponents = Opponents::new(["god_18", "god_76", "god_82"]).expect("three are allowed");

    let response = client
        .counter_picks(
            Rank::Master,
            Role::Mid,
            opponents,
            CounterPickOptions::default(),
        )
        .await
        .expect("counter-picks should load");

    let picks = &response.data.picks;
    assert_eq!(picks.len(), 8);
    let best = &picks[0];
    assert_eq!(best.god, "god_90");
    assert_eq!(best.games, 1866);
    assert_eq!(best.win_rate, Some(0.567));

    let matchups: Vec<(&str, u64, u64, Option<f64>)> = best
        .matchups
        .iter()
        .map(|matchup| {
            (
                matchup.opponent.as_str(),
                matchup.games,
                matchup.wins,
                matchup.delta,
            )
        })
        .collect();
    assert_eq!(
        matchups,
        [
            ("god_18", 49, 30, Some(0.0453)),
            ("god_76", 156, 92, Some(0.0228)),
            ("god_82", 176, 97, Some(-0.0159)),
        ]
    );
    // `against` repeats the matchup with the fewest games.
    assert_eq!(best.against.games, 49);
    assert_eq!(best.against.wins, 30);
    assert_eq!(best.against.win_rate, Some(0.6122));
    assert_eq!(best.against.delta, Some(0.0453));

    let last = &picks[7];
    assert_eq!(last.god, "god_70");
    assert_eq!(last.against.games, 32);
    assert_eq!(last.against.delta, Some(-0.0032));
}

#[tokio::test]
async fn counter_picks_describe_the_opponents_the_cohort_the_count_and_names() {
    let server = server_with(THREE_OPPONENTS_ETAG, THREE_OPPONENTS).await;
    let client = client_for(&server);
    let opponents = Opponents::new(["god_18", "god_76", "god_82"]).expect("three are allowed");

    let response = client
        .counter_picks(
            Rank::Master,
            Role::Mid,
            opponents,
            CounterPickOptions::default(),
        )
        .await
        .expect("counter-picks should load");

    let data = &response.data;
    let named: Vec<&str> = data.opponents.iter().map(|o| o.god.as_str()).collect();
    assert_eq!(named, ["god_18", "god_76", "god_82"]);
    let achilles = &data.opponents[0];
    assert_eq!(achilles.roles.len(), 2);
    assert_eq!(achilles.roles[0].role, Role::Solo);
    assert_eq!(achilles.roles[0].games, 385);
    assert_eq!(achilles.roles[0].wins, 191);
    assert_eq!(achilles.roles[0].win_rate, Some(0.4961));
    assert_eq!(achilles.roles[0].share, Some(0.5524));
    assert_eq!(achilles.roles[1].role, Role::Jungle);
    assert_eq!(data.opponents[2].roles[1].role, Role::Carry);

    assert_eq!(data.computed_at.as_deref(), Some("2026-12-18T01:14:44Z"));
    let sample = data.sample.as_ref().expect("sample");
    assert_eq!(sample.matches, 21840);
    assert_eq!(sample.games, 34243);
    assert_eq!(sample.wins, 17840);
    assert_eq!(sample.win_rate, Some(0.521));
    assert_eq!(sample.players_per_match, 1.566);
    let count = data.count.as_ref().expect("count");
    assert_eq!(count.matched, 8);
    assert_eq!(count.returned, 8);
    assert_eq!(data.names["god_90"], "Vulcan");
    assert_eq!(data.names["god_18"], "Achilles");
}

#[tokio::test]
async fn counter_picks_response_carries_release_etag_and_cache_lifetime() {
    let server = server_with(ONE_OPPONENT_ETAG, ONE_OPPONENT).await;
    let client = client_for(&server);

    let response = client
        .counter_picks(
            Rank::Master,
            Role::Mid,
            achilles(),
            CounterPickOptions::default(),
        )
        .await
        .expect("counter-picks should load");

    assert_eq!(response.release, RELEASE);
    assert_eq!(response.etag.as_deref(), Some(ONE_OPPONENT_ETAG));
    assert_eq!(response.cache_lifetime, Some(Duration::from_secs(300)));
}

#[tokio::test]
async fn counter_picks_with_default_options_send_only_rank_role_and_opponent() {
    let server = server_with(ONE_OPPONENT_ETAG, ONE_OPPONENT).await;
    let client = client_for(&server);

    client
        .counter_picks(
            Rank::Master,
            Role::Mid,
            achilles(),
            CounterPickOptions::default(),
        )
        .await
        .expect("counter-picks should load");

    let (path, query) = only_request(&server).await;
    assert_eq!(path, PICKS_PATH);
    assert_eq!(
        query.as_deref(),
        Some("rank=master&role=mid&opponent=god_18")
    );
}

/// The opponents go in one `opponent` parameter, separated by commas, which
/// the query string carries percent-encoded. The three-opponent fixture was
/// recorded from a request written exactly this way.
#[tokio::test]
async fn counter_picks_send_the_opponents_as_one_comma_separated_parameter() {
    let server = server_with(THREE_OPPONENTS_ETAG, THREE_OPPONENTS).await;
    let client = client_for(&server);
    let opponents = Opponents::new(["god_18", "god_76", "god_82"]).expect("three are allowed");

    client
        .counter_picks(
            Rank::Master,
            Role::Mid,
            opponents,
            CounterPickOptions::default(),
        )
        .await
        .expect("counter-picks should load");

    let (path, query) = only_request(&server).await;
    assert_eq!(path, PICKS_PATH);
    assert_eq!(
        query.as_deref(),
        Some("rank=master&role=mid&opponent=god_18%2Cgod_76%2Cgod_82")
    );
}

#[tokio::test]
async fn counter_picks_send_five_named_opponents_and_every_option_as_documented() {
    let server = server_with(ONE_OPPONENT_ETAG, ONE_OPPONENT).await;
    let client = client_for(&server);
    let opponents = Opponents::new(["Thor", "Anubis", "Ymir", "Morgan Le Fay", "god_18"])
        .expect("five are allowed");

    let options = CounterPickOptions::new()
        .window(StatsWindow::Patch("ob50".to_owned()))
        .order(CounterPickOrder::Delta)
        .min_games(0)
        .limit(3)
        .release(RELEASE);
    client
        .counter_picks(Rank::Obsidian, Role::Jungle, opponents, options)
        .await
        .expect("counter-picks should load");

    let (path, query) = only_request(&server).await;
    assert_eq!(path, PICKS_PATH);
    assert_eq!(
        query.as_deref(),
        Some(
            "rank=obsidian&role=jungle&opponent=Thor%2CAnubis%2CYmir%2CMorgan+Le+Fay%2Cgod_18\
             &window=ob50&order=delta&minGames=0&limit=3&release=r1797556484-e85ff0bde96f4bb4"
        )
    );
    assert_eq!(CounterPickOrder::Best.as_str(), "best");
    assert_eq!(CounterPickOrder::Delta.as_str(), "delta");
}

#[test]
fn opponents_hold_one_to_five_gods_in_the_order_given() {
    let one = Opponents::new(["Thor"]).expect("one is allowed");
    assert_eq!(one.as_slice(), ["Thor"]);

    let names = vec![
        "a".to_owned(),
        "b".to_owned(),
        "c".to_owned(),
        "d".to_owned(),
        "e".to_owned(),
    ];
    let five = Opponents::new(names.clone()).expect("five are allowed");
    assert_eq!(five.as_slice(), names);
}

#[test]
fn no_opponents_or_more_than_five_cannot_be_built() {
    assert_eq!(
        Opponents::new(Vec::<String>::new()),
        Err(OpponentsError::Empty)
    );
    assert_eq!(
        Opponents::new(["a", "b", "c", "d", "e", "f"]),
        Err(OpponentsError::TooMany { count: 6 })
    );
    assert_eq!(
        OpponentsError::TooMany { count: 6 }.to_string(),
        "6 opponents were named, but the API accepts at most 5"
    );
    assert_eq!(
        OpponentsError::Empty.to_string(),
        "no opponent was named, but the API needs at least one"
    );
}

/// A comma separates opponents in the request, so a name holding one would
/// be read as two opponents, and a blank name as none.
#[test]
fn an_opponent_name_cannot_be_blank_or_hold_a_comma() {
    assert_eq!(
        Opponents::new(["Thor", "Anubis,Ymir"]),
        Err(OpponentsError::InvalidName {
            name: "Anubis,Ymir".to_owned()
        })
    );
    assert_eq!(
        Opponents::new(["Thor", "  "]),
        Err(OpponentsError::InvalidName {
            name: "  ".to_owned()
        })
    );
}

/// Deserializing goes through the same check, so a stored list cannot
/// smuggle in a sixth opponent.
#[test]
fn opponents_keep_their_bound_through_serde() {
    let three = Opponents::new(["Thor", "Anubis", "Ymir"]).expect("three are allowed");
    let json = serde_json::to_string(&three).expect("opponents serialize");
    assert_eq!(json, r#"["Thor","Anubis","Ymir"]"#);
    assert_eq!(
        serde_json::from_str::<Opponents>(&json).expect("three deserialize"),
        three
    );

    assert!(serde_json::from_str::<Opponents>("[]").is_err());
    assert!(serde_json::from_str::<Opponents>(r#"["a","b","c","d","e","f"]"#).is_err());
}

/// The recorded 400 the API gives when `role` is missing. The method always
/// sends a role, so this can only come back for a role the API does not
/// accept, such as an unknown one; either way it surfaces as an API error.
#[tokio::test]
async fn counter_picks_report_the_apis_400_as_an_api_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(
            ResponseTemplate::new(400)
                .insert_header("Cache-Control", "no-store")
                .set_body_raw(MISSING_ROLE, "application/problem+json; charset=utf-8"),
        )
        .mount(&server)
        .await;
    let client = client_for(&server);

    let error = client
        .counter_picks(
            Rank::Master,
            Role::Unknown("roamer".to_owned()),
            achilles(),
            CounterPickOptions::default(),
        )
        .await
        .expect_err("a 400 should fail");

    let Error::Api(api) = error else {
        panic!("expected an API error, got {error:?}");
    };
    assert_eq!(api.status, 400);
    assert_eq!(api.code, ErrorCode::MissingParameter);
    assert_eq!(api.invalid_params.len(), 1);
    assert_eq!(api.invalid_params[0].name, "role");
    assert_eq!(api.invalid_params[0].reason, InvalidParamReason::Missing);
    assert_eq!(
        api.invalid_params[0].allowed.as_deref(),
        Some(&["solo", "jungle", "mid", "carry", "support"].map(str::to_owned)[..])
    );
}

#[tokio::test]
async fn counter_picks_send_a_prior_etag_and_report_not_modified() {
    let server = revalidating_server(PICKS_PATH, ONE_OPPONENT_ETAG, ONE_OPPONENT).await;
    let client = client_for(&server);

    let outcome = client
        .counter_picks(
            Rank::Master,
            Role::Mid,
            achilles(),
            CounterPickOptions::default(),
        )
        .if_none_match(ONE_OPPONENT_ETAG)
        .await
        .expect("a 304 is not an error");

    let Revalidated::NotModified(not_modified) = outcome else {
        panic!("expected not modified, got {outcome:?}");
    };
    assert_eq!(not_modified.etag.as_deref(), Some(ONE_OPPONENT_ETAG));
    assert_eq!(not_modified.cache_lifetime, Some(Duration::from_secs(300)));
    assert_eq!(
        only_if_none_match(&server).await.as_deref(),
        Some(ONE_OPPONENT_ETAG)
    );
    let (path, query) = only_request(&server).await;
    assert_eq!(path, PICKS_PATH);
    assert_eq!(
        query.as_deref(),
        Some("rank=master&role=mid&opponent=god_18")
    );
}

#[tokio::test]
async fn counter_picks_with_a_stale_etag_return_fresh_data() {
    let server = revalidating_server(PICKS_PATH, ONE_OPPONENT_ETAG, ONE_OPPONENT).await;
    let client = client_for(&server);

    let outcome = client
        .counter_picks(
            Rank::Master,
            Role::Mid,
            achilles(),
            CounterPickOptions::default(),
        )
        .if_none_match(THREE_OPPONENTS_ETAG)
        .await
        .expect("counter-picks should load");

    let Revalidated::Fresh(response) = outcome else {
        panic!("expected fresh data, got {outcome:?}");
    };
    assert_eq!(response.data.picks[0].god, "god_76");
    assert_eq!(response.etag.as_deref(), Some(ONE_OPPONENT_ETAG));
    assert_eq!(
        only_if_none_match(&server).await.as_deref(),
        Some(THREE_OPPONENTS_ETAG)
    );
}

/// Hand-written body, not a recording: fields and role values the API might
/// add later must not break decoding, and neither must the nulls its schema
/// allows but the recordings never show, a pick without games against one of
/// several opponents (which `minGames=0` allows), or a `meta` without the
/// optional parts.
#[tokio::test]
async fn counter_picks_tolerate_unknown_fields_unknown_roles_nulls_and_a_bare_meta() {
    let body = r#"{
        "data": [{
            "god": "god_1000", "games": 0, "wins": 0,
            "winRate": null, "winRateLowerBound": null, "winRateUpperBound": null,
            "against": {
                "games": 0, "wins": 0, "winRate": null,
                "winRateLowerBound": null, "winRateUpperBound": null, "delta": null,
                "anAgainstFieldFromTheFuture": 1
            },
            "matchups": [{
                "opponent": "god_1001", "games": 0, "wins": 0, "winRate": null,
                "winRateLowerBound": null, "winRateUpperBound": null, "delta": null,
                "aMatchupFieldFromTheFuture": []
            }],
            "aPickFieldFromTheFuture": "x"
        }, {
            "god": "god_1002", "games": 3, "wins": 2, "winRate": 0.6667,
            "winRateLowerBound": 0.2077, "winRateUpperBound": 0.9385,
            "against": {
                "games": 1, "wins": 1, "winRate": 1,
                "winRateLowerBound": 0.2065, "winRateUpperBound": 1
            }
        }],
        "meta": {
            "release": "r1797556484-e85ff0bde96f4bb4",
            "opponents": [{
                "god": "god_1001",
                "roles": [{
                    "role": "roamer", "games": 0, "wins": 0, "winRate": null,
                    "winRateLowerBound": null, "winRateUpperBound": null, "share": null,
                    "aRoleFieldFromTheFuture": 1
                }],
                "anOpponentFieldFromTheFuture": 2
            }, {"god": "god_1003"}],
            "notes": [{"code": "a_code_from_the_future", "message": "Hello."}],
            "aMetaFieldFromTheFuture": [1, 2, 3]
        },
        "aNewTopLevelField": "ignored"
    }"#;
    let server = server_with("\"hand-written\"", body).await;
    let client = client_for(&server);

    let response = client
        .counter_picks(
            Rank::Master,
            Role::Mid,
            achilles(),
            CounterPickOptions::default(),
        )
        .await
        .expect("counter-picks should load");

    assert_eq!(response.release, RELEASE);
    let picks = &response.data.picks;
    assert_eq!(picks[0].god, "god_1000");
    assert_eq!(picks[0].win_rate, None);
    assert_eq!(picks[0].against.games, 0);
    assert_eq!(picks[0].against.win_rate, None);
    assert_eq!(picks[0].against.delta, None);
    assert_eq!(picks[0].matchups[0].opponent, "god_1001");
    assert_eq!(picks[0].matchups[0].win_rate_upper_bound, None);
    assert_eq!(picks[0].matchups[0].delta, None);
    assert_eq!(picks[1].against.win_rate, Some(1.0));
    assert_eq!(picks[1].against.delta, None);
    assert!(picks[1].matchups.is_empty());

    let opponents = &response.data.opponents;
    assert_eq!(
        opponents[0].roles[0].role,
        Role::Unknown("roamer".to_owned())
    );
    assert_eq!(opponents[0].roles[0].share, None);
    assert_eq!(opponents[1].god, "god_1003");
    assert!(opponents[1].roles.is_empty());

    assert_eq!(response.data.computed_at, None);
    assert_eq!(response.data.sample, None);
    assert_eq!(response.data.count, None);
    assert!(response.data.names.is_empty());
}
