//! Typed errors through the public client against a local mock server.
//!
//! The `error.*.json` fixtures and the release-expired fixture are real
//! `application/problem+json` bodies recorded from the API; each test names
//! the request that produced its body. The mock serves them on whichever
//! route the test calls, because this crate's typed parameters cannot
//! provoke most of them.
//!
//! Codes that could not be recorded without breaking or overloading the API
//! (`method_not_allowed`, `rate_limited`, `internal`, `stats_pending`,
//! `builds_pending`) use hand-written bodies copied from the examples in the
//! API's OpenAPI document and errors page; each test says so.

use std::time::Duration;

use serde::Serialize;
use serde::de::DeserializeOwned;
use smitebrain_api::{
    ApiError, Client, Error, ErrorCode, GodStatsOptions, GodsOptions, InvalidParam,
    InvalidParamReason, Rank, Revalidated, Suggestion, SuggestionType,
};
use wiremock::matchers::method;
use wiremock::{Mock, MockServer, ResponseTemplate};

/// The `Content-Type` the real API sends with every error body.
const PROBLEM_JSON: &str = "application/problem+json; charset=utf-8";

/// Recorded from `GET /v1/stats/gods` (no rank).
const MISSING_PARAMETER: &str = include_str!("fixtures/error.missing-parameter.json");
/// Recorded from `GET /v1/stats/gods?rank=bronze`.
const INVALID_PARAMETER: &str = include_str!("fixtures/error.invalid-parameter.json");
/// Recorded from `GET /v1/stats/gods?rank=master&bogus=1`.
const UNKNOWN_PARAMETER: &str = include_str!("fixtures/error.unknown-parameter.json");
/// Recorded from `GET /v1/gods/god_999999`.
const NOT_FOUND: &str = include_str!("fixtures/error.not-found.json");
/// Recorded from `GET /v1/gods/achiles`.
const NOT_FOUND_WITH_SUGGESTIONS: &str = include_str!("fixtures/error.not-found-suggestions.json");
/// Recorded from
/// `GET /v1/stats/gods?rank=master&release=r9999999999-0000000000000000`.
const UNKNOWN_RELEASE: &str = include_str!("fixtures/error.unknown-release.json");
/// Recorded from `GET /v1/gods?release=r1700000000-0000000000000000` while
/// release `r1797556484-e85ff0bde96f4bb4` was current.
const RELEASE_EXPIRED: &str =
    include_str!("fixtures/release-expired.r1797556484-e85ff0bde96f4bb4.json");

/// Hand-written: the `rate_limited` example from the API's OpenAPI document.
const RATE_LIMITED: &str = r#"{"title":"Rate limit reached","status":429,"code":"rate_limited","detail":"Too many requests. Retry in 60 seconds.","retryable":true,"type":"https://api.smitebrain.com/docs/errors.md#rate-limited"}"#;
/// Hand-written: the `stats_pending` example from the API's errors page.
const STATS_PENDING: &str = r#"{"title":"Stats are not ready","status":503,"code":"stats_pending","detail":"Next patch stats aren't ready. Stats are recomputed every day. Try window=previous-patch.","invalidParams":[{"name":"window","reason":"invalid","allowed":["previous-patch","7d","14d","30d"]}],"retryable":true,"type":"https://api.smitebrain.com/docs/errors.md#stats-pending"}"#;

fn client_for(server: &MockServer) -> Client {
    Client::builder().base_url(server.uri()).build()
}

/// A server that answers every GET with `response`.
async fn server_answering(response: ResponseTemplate) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(response)
        .mount(&server)
        .await;
    server
}

fn problem(status: u16, body: &str) -> ResponseTemplate {
    ResponseTemplate::new(status)
        .insert_header("Cache-Control", "no-store")
        .set_body_raw(body, PROBLEM_JSON)
}

/// Ask for god stats from a server that answers with `response`, and return
/// the error the call fails with.
async fn error_from(response: ResponseTemplate) -> Error {
    let server = server_answering(response).await;
    client_for(&server)
        .god_stats(Rank::Master, GodStatsOptions::default())
        .await
        .expect_err("a non-success status should fail")
}

/// As [`error_from`], and the error must be an API error.
async fn api_error_from(response: ResponseTemplate) -> ApiError {
    match error_from(response).await {
        Error::Api(error) => *error,
        other => panic!("expected an API error, got {other:?}"),
    }
}

// --- One test per documented code -----------------------------------------

#[tokio::test]
async fn missing_parameter_is_a_typed_code() {
    let error = api_error_from(problem(400, MISSING_PARAMETER)).await;

    assert_eq!(error.code, ErrorCode::MissingParameter);
    assert_eq!(error.status, 400);
}

#[tokio::test]
async fn invalid_parameter_is_a_typed_code() {
    let error = api_error_from(problem(400, INVALID_PARAMETER)).await;

    assert_eq!(error.code, ErrorCode::InvalidParameter);
    assert_eq!(error.status, 400);
}

#[tokio::test]
async fn unknown_parameter_is_a_typed_code() {
    let error = api_error_from(problem(400, UNKNOWN_PARAMETER)).await;

    assert_eq!(error.code, ErrorCode::UnknownParameter);
    assert_eq!(error.status, 400);
}

#[tokio::test]
async fn not_found_is_a_typed_code() {
    let error = api_error_from(problem(404, NOT_FOUND)).await;

    assert_eq!(error.code, ErrorCode::NotFound);
    assert_eq!(error.status, 404);
    assert!(error.suggestions.is_empty());
}

#[tokio::test]
async fn unknown_release_is_a_typed_code() {
    let error = api_error_from(problem(404, UNKNOWN_RELEASE)).await;

    assert_eq!(error.code, ErrorCode::UnknownRelease);
    assert_eq!(error.status, 404);
}

#[tokio::test]
async fn release_expired_is_a_typed_code() {
    let server = server_answering(problem(410, RELEASE_EXPIRED)).await;

    let error = client_for(&server)
        .gods(GodsOptions::new().release("r1700000000-0000000000000000"))
        .await
        .expect_err("an expired release should fail");

    let api = error.api().expect("an API error");
    assert_eq!(api.code, ErrorCode::ReleaseExpired);
    assert_eq!(api.status, 410);
    assert!(!api.retryable);
}

/// Hand-written body: the `method_not_allowed` example from the API's
/// OpenAPI document. This crate only sends GET, so it cannot be recorded
/// through it.
#[tokio::test]
async fn method_not_allowed_is_a_typed_code() {
    let body = r#"{"title":"Method not allowed","status":405,"code":"method_not_allowed","detail":"Use GET, HEAD, OPTIONS.","retryable":false,"type":"https://api.smitebrain.com/docs/errors.md#method-not-allowed"}"#;

    let error =
        api_error_from(problem(405, body).insert_header("Allow", "GET, HEAD, OPTIONS")).await;

    assert_eq!(error.code, ErrorCode::MethodNotAllowed);
    assert_eq!(error.status, 405);
}

/// Hand-written body ([`RATE_LIMITED`]): provoking a real 429 would mean
/// flooding the API.
#[tokio::test]
async fn rate_limited_is_a_typed_code() {
    let error = api_error_from(problem(429, RATE_LIMITED).insert_header("Retry-After", "60")).await;

    assert_eq!(error.code, ErrorCode::RateLimited);
    assert_eq!(error.status, 429);
    assert!(error.retryable);
}

/// Hand-written body: the `internal` example from the API's OpenAPI
/// document. A real 500 cannot be provoked on demand.
#[tokio::test]
async fn internal_is_a_typed_code() {
    let body = r#"{"title":"Internal error","status":500,"code":"internal","detail":"The API couldn't read the publication.","retryable":false,"type":"https://api.smitebrain.com/docs/errors.md#internal"}"#;

    let error = api_error_from(problem(500, body)).await;

    assert_eq!(error.code, ErrorCode::Internal);
    assert_eq!(error.status, 500);
    assert!(!error.retryable);
}

/// Hand-written body ([`STATS_PENDING`]): the API only answers this in the
/// hours after a new patch.
#[tokio::test]
async fn stats_pending_is_a_typed_code() {
    let error = api_error_from(problem(503, STATS_PENDING)).await;

    assert_eq!(error.code, ErrorCode::StatsPending);
    assert_eq!(error.status, 503);
    assert!(error.retryable);
    assert_eq!(
        error.invalid_params[0].allowed.as_deref(),
        Some(
            &[
                "previous-patch".to_owned(),
                "7d".to_owned(),
                "14d".to_owned(),
                "30d".to_owned()
            ][..]
        )
    );
}

/// Hand-written body: the `builds_pending` example from the API's OpenAPI
/// document. The API only answers this before recent builds are published.
#[tokio::test]
async fn builds_pending_is_a_typed_code() {
    let body = r#"{"title":"Recent builds are not ready","status":503,"code":"builds_pending","detail":"Recent builds haven't been published yet.","retryable":true,"type":"https://api.smitebrain.com/docs/errors.md#builds-pending"}"#;

    let error = api_error_from(problem(503, body)).await;

    assert_eq!(error.code, ErrorCode::BuildsPending);
    assert_eq!(error.status, 503);
    assert!(error.retryable);
}

/// Hand-written body: a code this crate has no variant for. `ambiguous_name`
/// is documented for the API's MCP interface only.
#[tokio::test]
async fn an_unrecognised_code_maps_to_the_catch_all_not_a_decode_failure() {
    let body = r#"{"title":"Ambiguous name","status":400,"code":"ambiguous_name","detail":"3 other names match.","retryable":false,"type":"https://api.smitebrain.com/docs/errors.md#ambiguous-name","somethingNew":{"a":1}}"#;

    let error = api_error_from(problem(400, body)).await;

    assert_eq!(error.code, ErrorCode::Unknown("ambiguous_name".to_owned()));
    assert_eq!(error.code.as_str(), "ambiguous_name");
    assert_eq!(error.title, "Ambiguous name");
    assert_eq!(error.detail, "3 other names match.");
    assert_eq!(error.status, 400);
}

// --- What an API error carries --------------------------------------------

#[tokio::test]
async fn an_api_error_exposes_title_status_detail_retryable_and_invalid_params() {
    let error = api_error_from(problem(400, INVALID_PARAMETER)).await;

    assert_eq!(error.title, "Invalid parameter");
    assert_eq!(error.status, 400);
    assert_eq!(
        error.detail,
        "Invalid rank. Use obsidian (3,800 SR), master (4,400 SR) or demigod (5,000 SR). \
         Each rank includes all higher ranks. No data below Obsidian."
    );
    assert!(!error.retryable);
    assert_eq!(
        error.problem_type.as_deref(),
        Some("https://api.smitebrain.com/docs/errors.md#invalid-parameter")
    );
    assert_eq!(error.retry_after, None);
    assert!(error.suggestions.is_empty());

    assert_eq!(error.invalid_params.len(), 1);
    let param: &InvalidParam = &error.invalid_params[0];
    assert_eq!(param.name, "rank");
    assert_eq!(param.reason, InvalidParamReason::Invalid);
    assert_eq!(
        param.allowed,
        Some(vec![
            "obsidian".to_owned(),
            "master".to_owned(),
            "demigod".to_owned()
        ])
    );
    assert_eq!(param.expected, None);
    assert_eq!(param.accepted, None);
}

#[tokio::test]
async fn a_retryable_error_says_so() {
    let error = api_error_from(problem(503, STATS_PENDING)).await;

    assert!(error.retryable);
}

#[tokio::test]
async fn a_missing_parameter_is_named_with_its_reason() {
    let error = api_error_from(problem(400, MISSING_PARAMETER)).await;

    assert_eq!(error.invalid_params[0].name, "rank");
    assert_eq!(error.invalid_params[0].reason, InvalidParamReason::Missing);
}

#[tokio::test]
async fn an_unknown_parameter_lists_the_accepted_ones() {
    let error = api_error_from(problem(400, UNKNOWN_PARAMETER)).await;

    let param = &error.invalid_params[0];
    assert_eq!(param.name, "bogus");
    assert_eq!(param.reason, InvalidParamReason::Unknown);
    assert_eq!(param.allowed, None);
    let accepted: Vec<&str> = param
        .accepted
        .as_ref()
        .expect("accepted parameter names")
        .iter()
        .map(String::as_str)
        .collect();
    assert_eq!(
        accepted,
        [
            "rank", "role", "window", "release", "sort", "minGames", "limit"
        ]
    );
}

/// Hand-written body: the two-parameter example from the API's errors page,
/// with a reason this crate does not know added to the second entry.
#[tokio::test]
async fn an_invalid_parameter_can_carry_an_expected_format_and_an_unknown_reason() {
    let body = r#"{"title":"Invalid parameter","status":400,"code":"invalid_parameter","detail":"Invalid minGames. Use a whole number from 0 to 100000. Invalid limit. Use a whole number from 1 to 500.","invalidParams":[{"name":"minGames","reason":"repeated","expected":"a whole number from 0 to 100000"},{"name":"limit","reason":"deprecated","expected":"a whole number from 1 to 500"}],"retryable":false,"type":"https://api.smitebrain.com/docs/errors.md#invalid-parameter"}"#;

    let error = api_error_from(problem(400, body)).await;

    assert_eq!(error.invalid_params.len(), 2);
    assert_eq!(error.invalid_params[0].reason, InvalidParamReason::Repeated);
    assert_eq!(
        error.invalid_params[0].expected.as_deref(),
        Some("a whole number from 0 to 100000")
    );
    assert_eq!(
        error.invalid_params[1].reason,
        InvalidParamReason::Other("deprecated".to_owned())
    );
}

#[tokio::test]
async fn a_not_found_error_exposes_its_suggestions() {
    let error = api_error_from(problem(404, NOT_FOUND_WITH_SUGGESTIONS)).await;

    assert_eq!(error.code, ErrorCode::NotFound);
    assert_eq!(error.detail, "No god matches \"achiles\".");
    assert_eq!(error.suggestions.len(), 1);
    let suggestion: &Suggestion = &error.suggestions[0];
    assert_eq!(suggestion.id, "god_18");
    assert_eq!(suggestion.slug, "achilles");
    assert_eq!(suggestion.name, "Achilles");
    assert_eq!(suggestion.kind, None);
    assert_eq!(suggestion.tier, None);
    assert_eq!(suggestion.summary, None);
    assert_eq!(suggestion.god, None);
}

/// Hand-written body following the documented suggestion schema: the API
/// adds `type`, `tier`, `summary` and `god` when a name is ambiguous, and no
/// such response was recorded.
#[tokio::test]
async fn an_ambiguous_suggestion_carries_its_type_tier_summary_and_god() {
    let body = r#"{"title":"Not found","status":404,"code":"not_found","detail":"No item matches \"blood\".","suggestions":[{"id":"item_2","slug":"bloodforge","name":"Bloodforge","type":"item","tier":3,"summary":"Lifesteal and power."},{"id":"aspect_7","slug":"aspect-of-blood","name":"Aspect of Blood","type":"aspect","tier":null,"summary":null,"god":"god_18"},{"id":"item_9","slug":"blood-rune","name":"Blood Rune","type":"rune"}],"retryable":false,"type":"https://api.smitebrain.com/docs/errors.md#not-found"}"#;

    let error = api_error_from(problem(404, body)).await;

    let [item, aspect, rune] = &error.suggestions[..] else {
        panic!("expected three suggestions, got {:?}", error.suggestions);
    };
    assert_eq!(item.kind, Some(SuggestionType::Item));
    assert_eq!(item.tier, Some(3));
    assert_eq!(item.summary.as_deref(), Some("Lifesteal and power."));
    assert_eq!(item.god, None);
    assert_eq!(aspect.kind, Some(SuggestionType::Aspect));
    assert_eq!(aspect.tier, None);
    assert_eq!(aspect.summary, None);
    assert_eq!(aspect.god.as_deref(), Some("god_18"));
    assert_eq!(rune.kind, Some(SuggestionType::Unknown("rune".to_owned())));
}

// --- Rate limiting --------------------------------------------------------

/// Hand-written body ([`RATE_LIMITED`]) with the `Retry-After` the API
/// documents: whole seconds.
#[tokio::test]
async fn a_429_is_a_rate_limited_error_carrying_the_retry_after_duration() {
    let error = error_from(problem(429, RATE_LIMITED).insert_header("Retry-After", "37")).await;

    assert_eq!(error.retry_after(), Some(Duration::from_secs(37)));
    let api = error.api().expect("an API error");
    assert_eq!(api.code, ErrorCode::RateLimited);
    assert_eq!(api.status, 429);
    assert_eq!(api.retry_after, Some(Duration::from_secs(37)));
    assert_eq!(api.title, "Rate limit reached");
    assert!(api.retryable);
}

#[tokio::test]
async fn a_429_without_retry_after_reports_no_duration() {
    let error = api_error_from(problem(429, RATE_LIMITED)).await;

    assert_eq!(error.code, ErrorCode::RateLimited);
    assert_eq!(error.retry_after, None);
}

/// `Retry-After` may also be an HTTP date. The API documents whole seconds
/// only, and this crate does not parse the date form.
#[tokio::test]
async fn a_retry_after_that_is_not_whole_seconds_reports_no_duration() {
    for value in ["Wed, 21 Oct 2026 07:28:00 GMT", "-5", "1.5", "soon"] {
        let error =
            api_error_from(problem(429, RATE_LIMITED).insert_header("Retry-After", value)).await;

        assert_eq!(error.code, ErrorCode::RateLimited, "{value}");
        assert_eq!(error.retry_after, None, "{value}");
    }
}

/// Hand-written: a 429 from something in front of the API, such as a proxy,
/// which does not send the API's problem body.
#[tokio::test]
async fn a_429_without_a_problem_body_is_still_rate_limited_with_its_retry_after() {
    let error = api_error_from(
        ResponseTemplate::new(429)
            .insert_header("Retry-After", "12")
            .set_body_raw("error code: 1015", "text/plain; charset=UTF-8"),
    )
    .await;

    assert_eq!(error.code, ErrorCode::RateLimited);
    assert_eq!(error.status, 429);
    assert_eq!(error.retry_after, Some(Duration::from_secs(12)));
    assert!(error.retryable);
    assert_eq!(error.problem_type, None);
}

/// Hand-written body: the API can ask for a wait on other statuses too.
#[tokio::test]
async fn retry_after_is_reported_on_other_statuses_too() {
    let error = error_from(problem(503, STATS_PENDING).insert_header("Retry-After", "300")).await;

    assert_eq!(error.retry_after(), Some(Duration::from_secs(300)));
}

// --- Non-success responses that are not problem+json -----------------------

#[tokio::test]
async fn an_error_status_with_an_empty_body_keeps_its_status() {
    let error = api_error_from(ResponseTemplate::new(500)).await;

    assert_eq!(error.status, 500);
    assert_eq!(error.code, ErrorCode::Unknown(String::new()));
    assert_eq!(error.title, "Internal Server Error");
    assert_eq!(error.detail, "");
    assert!(!error.retryable);
    assert!(error.invalid_params.is_empty());
    assert!(error.suggestions.is_empty());
    assert_eq!(error.problem_type, None);
}

/// Hand-written: the kind of page a gateway serves when the API is down.
#[tokio::test]
async fn an_error_status_with_an_html_body_keeps_its_status() {
    let error = api_error_from(
        ResponseTemplate::new(502).set_body_raw("<html><h1>Bad gateway</h1></html>", "text/html"),
    )
    .await;

    assert_eq!(error.status, 502);
    assert_eq!(error.code, ErrorCode::Unknown(String::new()));
    assert_eq!(error.title, "Bad Gateway");
    assert!(error.retryable, "a gateway failure is worth retrying");
}

/// Hand-written: JSON, but not the API's problem shape.
#[tokio::test]
async fn an_error_status_with_other_json_keeps_its_status() {
    let error = api_error_from(ResponseTemplate::new(403).set_body_raw(
        r#"{"error":"forbidden","status":"nope"}"#,
        "application/json",
    ))
    .await;

    assert_eq!(error.status, 403);
    assert_eq!(error.code, ErrorCode::Unknown(String::new()));
    assert!(!error.retryable);
}

/// Hand-written: the HTTP status wins over a `status` member that disagrees.
#[tokio::test]
async fn the_http_status_wins_over_the_status_in_the_body() {
    let body = r#"{"title":"Internal error","status":500,"code":"internal","detail":"x","retryable":false,"type":"about:blank"}"#;

    let error = api_error_from(problem(503, body)).await;

    assert_eq!(error.status, 503);
    assert_eq!(error.code, ErrorCode::Internal);
}

#[tokio::test]
async fn an_error_on_a_conditional_request_is_the_same_api_error() {
    let server = server_answering(problem(410, RELEASE_EXPIRED)).await;

    let result = client_for(&server)
        .gods(GodsOptions::new().release("r1700000000-0000000000000000"))
        .if_none_match("\"abc\"")
        .await;

    match result {
        Err(Error::Api(error)) => assert_eq!(error.code, ErrorCode::ReleaseExpired),
        Err(other) => panic!("expected an API error, got {other:?}"),
        Ok(Revalidated::Fresh(_) | Revalidated::NotModified(_)) => panic!("a 410 should fail"),
    }
}

// --- Transport and decode failures ----------------------------------------

#[tokio::test]
async fn a_connection_failure_is_a_transport_error() {
    // Find a free port, then close it again so nothing is listening there.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port");
    let address = listener.local_addr().expect("the bound address");
    drop(listener);
    let client = Client::builder()
        .base_url(format!("http://{address}"))
        .build();

    let error = client
        .manifest()
        .await
        .expect_err("nothing is listening on the port");

    match &error {
        Error::Transport(source) => assert!(source.is_connect(), "{source:?}"),
        other => panic!("expected a transport error, got {other:?}"),
    }
    assert!(error.api().is_none());
    assert_eq!(error.retry_after(), None);
}

/// Hand-written body: valid JSON in the success envelope, but `data` is not
/// the list of gods the endpoint returns.
#[tokio::test]
async fn a_success_body_of_the_wrong_shape_is_a_decode_error() {
    let server = server_answering(ResponseTemplate::new(200).set_body_raw(
        r#"{"data":{"unexpected":true},"meta":{"release":"r1797556484-e85ff0bde96f4bb4"}}"#,
        "application/json",
    ))
    .await;

    let error = client_for(&server)
        .gods(GodsOptions::default())
        .await
        .expect_err("the body is not a god list");

    assert!(matches!(error, Error::Decode(_)), "{error:?}");
    assert!(error.api().is_none());
}

#[tokio::test]
async fn a_success_body_that_is_not_json_is_a_decode_error() {
    let server = server_answering(
        ResponseTemplate::new(200).set_body_raw("<html>maintenance</html>", "text/html"),
    )
    .await;

    let error = client_for(&server)
        .manifest()
        .await
        .expect_err("the body is not JSON");

    assert!(matches!(error, Error::Decode(_)), "{error:?}");
}

// --- Traits ---------------------------------------------------------------

#[tokio::test]
async fn errors_display_what_the_api_said() {
    let error = error_from(problem(400, INVALID_PARAMETER)).await;

    let shown = error.to_string();
    assert!(shown.contains("Invalid parameter"), "{shown}");
    assert!(shown.contains("400"), "{shown}");
    assert!(shown.contains("invalid_parameter"), "{shown}");
    assert!(shown.contains("Invalid rank. Use obsidian"), "{shown}");

    let bare = error_from(ResponseTemplate::new(502)).await.to_string();
    assert!(bare.contains("502"), "{bare}");
    assert!(bare.contains("Bad Gateway"), "{bare}");

    assert_eq!(ErrorCode::StatsPending.to_string(), "stats_pending");
}

#[tokio::test]
async fn an_api_error_can_be_cloned_and_compared() {
    let error = api_error_from(problem(404, NOT_FOUND_WITH_SUGGESTIONS)).await;

    assert_eq!(error.clone(), error);
}

#[test]
fn error_types_implement_the_standard_traits() {
    fn is_error<T: std::error::Error + std::fmt::Debug + Send + Sync + 'static>() {}
    fn is_storable<T: Clone + PartialEq + Serialize + DeserializeOwned>() {}

    is_error::<Error>();
    is_error::<ApiError>();
    is_storable::<ApiError>();
    is_storable::<ErrorCode>();
    is_storable::<InvalidParam>();
    is_storable::<InvalidParamReason>();
    is_storable::<Suggestion>();
    is_storable::<SuggestionType>();
}
