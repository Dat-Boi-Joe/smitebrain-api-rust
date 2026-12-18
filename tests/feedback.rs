//! Problem reports through the public client against a local mock server.
//!
//! The receipt fixture is synthetic, written from the API's OpenAPI
//! document: sending a real report to the live API from a test would file
//! it. The `rate_limited` body is hand-written from the same document.

use std::time::Duration;

use serde_json::json;
use smitebrain_api::{
    Client, Error, ErrorCode, FeedbackCategory, FeedbackError, FeedbackField, FeedbackReport,
    RetryPolicy,
};
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const RECEIPT: &str = include_str!("fixtures/feedback-receipt.synthetic.json");
const INVALID_PARAMETER: &str = include_str!("fixtures/error.invalid-parameter.json");
const RATE_LIMITED: &str = r#"{"title":"Rate limit reached","status":429,"code":"rate_limited","detail":"Too many requests. Retry in 60 seconds.","retryable":true,"type":"https://api.smitebrain.com/docs/errors.md#rate-limited"}"#;

fn client_for(server: &MockServer) -> Client {
    Client::builder().base_url(server.uri()).build()
}

fn accepted() -> ResponseTemplate {
    ResponseTemplate::new(202)
        .insert_header("RateLimit-Policy", "120;w=60")
        .set_body_raw(RECEIPT, "application/json")
}

#[tokio::test]
async fn a_minimal_report_sends_only_summary_and_category() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/feedback"))
        .and(body_json(json!({
            "summary": "Win rate looks too high",
            "category": "wrong_data",
        })))
        .respond_with(accepted())
        .expect(1)
        .mount(&server)
        .await;

    let receipt = client_for(&server)
        .feedback(FeedbackReport::new(
            FeedbackCategory::WrongData,
            "Win rate looks too high",
        ))
        .await
        .expect("the report should be accepted");

    assert!(receipt.accepted);
    assert_eq!(receipt.rate_limit_policy.as_deref(), Some("120;w=60"));
}

#[tokio::test]
async fn every_field_is_sent_when_set() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/feedback"))
        .and(header("content-type", "application/json"))
        .and(body_json(json!({
            "summary": "Missing patch",
            "category": "missing_data",
            "tool": "get_god_stats",
            "route": "/v1/stats/gods",
            "details": "Asked for window=ob51 and got nothing.",
        })))
        .respond_with(accepted())
        .expect(1)
        .mount(&server)
        .await;

    client_for(&server)
        .feedback(
            FeedbackReport::new(FeedbackCategory::MissingData, "Missing patch")
                .tool("get_god_stats")
                .route("/v1/stats/gods")
                .details("Asked for window=ob51 and got nothing."),
        )
        .await
        .expect("the report should be accepted");
}

#[tokio::test]
async fn each_category_is_sent_as_the_apis_value() {
    for (category, value) in [
        (FeedbackCategory::WrongData, "wrong_data"),
        (FeedbackCategory::MissingData, "missing_data"),
        (FeedbackCategory::Error, "error"),
        (FeedbackCategory::ConfusingDocs, "confusing_docs"),
        (FeedbackCategory::FeatureRequest, "feature_request"),
        (FeedbackCategory::Other, "other"),
    ] {
        assert_eq!(category.as_str(), value);
        assert_eq!(serde_json::to_value(category).unwrap(), json!(value));
    }
}

#[tokio::test]
async fn the_client_user_agent_is_sent() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/feedback"))
        .respond_with(accepted())
        .mount(&server)
        .await;
    let client = Client::builder()
        .base_url(server.uri())
        .user_agent_suffix("my-app/1.0")
        .build();

    client
        .feedback(FeedbackReport::new(FeedbackCategory::Other, "hello"))
        .await
        .expect("the report should be accepted");

    let received = server.received_requests().await.unwrap();
    let agent = received[0]
        .headers
        .get("user-agent")
        .unwrap()
        .to_str()
        .unwrap();
    assert!(agent.starts_with("smitebrain-api/"), "{agent}");
    assert!(agent.ends_with("my-app/1.0"), "{agent}");
}

#[tokio::test]
async fn a_report_that_breaks_a_limit_is_never_sent() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(accepted())
        .expect(0)
        .mount(&server)
        .await;
    let client = client_for(&server);

    let empty = client
        .feedback(FeedbackReport::new(FeedbackCategory::Other, ""))
        .await
        .unwrap_err();
    assert!(matches!(
        empty,
        Error::InvalidFeedback(FeedbackError::EmptySummary)
    ));

    let long_summary = client
        .feedback(FeedbackReport::new(
            FeedbackCategory::Other,
            "x".repeat(1001),
        ))
        .await
        .unwrap_err();
    assert!(matches!(
        long_summary,
        Error::InvalidFeedback(FeedbackError::TooLong {
            field: FeedbackField::Summary,
            max: 1000,
            length: 1001
        })
    ));

    let long_tool = client
        .feedback(FeedbackReport::new(FeedbackCategory::Other, "ok").tool("t".repeat(101)))
        .await
        .unwrap_err();
    assert!(matches!(
        long_tool,
        Error::InvalidFeedback(FeedbackError::TooLong {
            field: FeedbackField::Tool,
            ..
        })
    ));

    let long_route = client
        .feedback(FeedbackReport::new(FeedbackCategory::Other, "ok").route("r".repeat(101)))
        .await
        .unwrap_err();
    assert!(matches!(
        long_route,
        Error::InvalidFeedback(FeedbackError::TooLong {
            field: FeedbackField::Route,
            ..
        })
    ));

    let long_details = client
        .feedback(FeedbackReport::new(FeedbackCategory::Other, "ok").details("d".repeat(2001)))
        .await
        .unwrap_err();
    assert!(matches!(
        long_details,
        Error::InvalidFeedback(FeedbackError::TooLong {
            field: FeedbackField::Details,
            max: 2000,
            ..
        })
    ));
    // `expect(0)` is checked when the server is dropped.
}

#[tokio::test]
async fn a_report_exactly_at_each_limit_is_sent() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/feedback"))
        .respond_with(accepted())
        .expect(1)
        .mount(&server)
        .await;

    client_for(&server)
        .feedback(
            FeedbackReport::new(FeedbackCategory::Other, "s".repeat(1000))
                .tool("t".repeat(100))
                .route("r".repeat(100))
                .details("d".repeat(2000)),
        )
        .await
        .expect("limits are inclusive");
}

#[tokio::test]
async fn limits_count_characters_not_bytes() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/feedback"))
        .respond_with(accepted())
        .expect(1)
        .mount(&server)
        .await;

    // 1000 two-byte characters: over 1000 bytes, within 1000 characters.
    client_for(&server)
        .feedback(FeedbackReport::new(
            FeedbackCategory::Other,
            "é".repeat(1000),
        ))
        .await
        .expect("limits are in characters");
}

#[tokio::test]
async fn a_400_is_an_api_error_with_its_invalid_params() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/feedback"))
        .respond_with(
            ResponseTemplate::new(400).set_body_raw(INVALID_PARAMETER, "application/problem+json"),
        )
        .mount(&server)
        .await;

    let error = client_for(&server)
        .feedback(FeedbackReport::new(FeedbackCategory::Other, "hello"))
        .await
        .unwrap_err();

    let problem = error.api().expect("an API error");
    assert_eq!(problem.status, 400);
    assert_eq!(problem.code, ErrorCode::InvalidParameter);
    assert_eq!(problem.invalid_params.len(), 1);
}

#[tokio::test]
async fn a_429_is_rate_limited_with_its_retry_after() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/feedback"))
        .respond_with(
            ResponseTemplate::new(429)
                .insert_header("Retry-After", "37")
                .set_body_raw(RATE_LIMITED, "application/problem+json"),
        )
        .mount(&server)
        .await;

    let error = client_for(&server)
        .feedback(FeedbackReport::new(FeedbackCategory::Other, "hello"))
        .await
        .unwrap_err();

    assert_eq!(error.api().unwrap().code, ErrorCode::RateLimited);
    assert_eq!(error.retry_after(), Some(Duration::from_secs(37)));
}

#[tokio::test]
async fn a_report_is_sent_once_even_with_a_retry_policy() {
    for status in [429, 503] {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/feedback"))
            .respond_with(
                ResponseTemplate::new(status)
                    .insert_header("Retry-After", "0")
                    .set_body_raw(RATE_LIMITED, "application/problem+json"),
            )
            .expect(1)
            .mount(&server)
            .await;
        let client = Client::builder()
            .base_url(server.uri())
            .retry(RetryPolicy::new(5).backoff(Duration::from_millis(1)))
            .build();

        let error = client
            .feedback(FeedbackReport::new(FeedbackCategory::Other, "hello"))
            .await
            .unwrap_err();

        assert!(error.api().is_some(), "status {status}");
        // `expect(1)` is checked when the server is dropped at the end of
        // each iteration.
    }
}
