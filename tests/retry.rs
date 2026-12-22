//! Optional automatic retry through the public client against a local mock
//! server: off by default, bounded when on, waiting for `Retry-After`.
//!
//! The success body is a real `GET /v1` response recorded from release
//! `r1797556484-e85ff0bde96f4bb4`, and the not-found and invalid-parameter
//! bodies are recorded too. The `rate_limited`, `internal` and
//! `stats_pending` bodies are hand-written from the examples in the API's
//! OpenAPI document and errors page, because provoking them would mean
//! overloading or breaking the API.
//!
//! Time is paused in every test, so the waits take no real time: the Tokio
//! clock jumps forward whenever the client sleeps. The mock server runs on
//! its own thread and is not affected.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use smitebrain_api::{
    Client, ClientBuilder, Error, ErrorCode, FeedbackCategory, FeedbackReport, MediaRevalidated,
    RetryPolicy, Revalidated,
};
use tokio::time::Instant;
use wiremock::matchers::method;
use wiremock::{Mock, MockServer, ResponseTemplate};

const PROBLEM_JSON: &str = "application/problem+json; charset=utf-8";
const MANIFEST: &str = include_str!("fixtures/manifest.r1797556484-e85ff0bde96f4bb4.json");
/// Recorded from `GET /v1/gods/god_999999`.
const NOT_FOUND: &str = include_str!("fixtures/error.not-found.json");
/// Recorded from `GET /v1/stats/gods?rank=bronze`.
const INVALID_PARAMETER: &str = include_str!("fixtures/error.invalid-parameter.json");
/// Hand-written: the `rate_limited` example from the API's OpenAPI document.
const RATE_LIMITED: &str = r#"{"title":"Rate limit reached","status":429,"code":"rate_limited","detail":"Too many requests. Retry in 60 seconds.","retryable":true,"type":"https://api.smitebrain.com/docs/errors.md#rate-limited"}"#;
/// Hand-written: the `stats_pending` example from the API's errors page.
const STATS_PENDING: &str = r#"{"title":"Stats are not ready","status":503,"code":"stats_pending","detail":"Next patch stats aren't ready. Stats are recomputed every day. Try window=previous-patch.","invalidParams":[{"name":"window","reason":"invalid","allowed":["previous-patch","7d","14d","30d"]}],"retryable":true,"type":"https://api.smitebrain.com/docs/errors.md#stats-pending"}"#;
/// Hand-written: the `internal` example from the API's OpenAPI document.
const INTERNAL: &str = r#"{"title":"Internal error","status":500,"code":"internal","detail":"The API couldn't read the publication.","retryable":false,"type":"https://api.smitebrain.com/docs/errors.md#internal"}"#;
/// The synthetic 4x4 PNG the media tests use, not game art.
const ICON: &[u8] = include_bytes!("fixtures/media-icon.synthetic.png");
/// The path of a real god icon URL, as the god catalogue gives it.
const ICON_PATH: &str = "/v1/media/gods/icons/achilles.png";
/// The `ETag` the real API sent with a god icon, quotes included.
const ETAG: &str = "\"3bdea5f0eae64e87867a420489e670e69fe9e29147341e6d944395862b86d1b2\"";

fn rate_limited(retry_after: &str) -> ResponseTemplate {
    ResponseTemplate::new(429)
        .insert_header("Retry-After", retry_after)
        .set_body_raw(RATE_LIMITED, PROBLEM_JSON)
}

fn manifest() -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(MANIFEST, "application/json")
}

/// A server that answers its first `failures` GETs with `failure` and every
/// later one with `then`.
async fn server_failing(
    failures: u64,
    failure: ResponseTemplate,
    then: ResponseTemplate,
) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(failure)
        .up_to_n_times(failures)
        .with_priority(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .respond_with(then)
        .with_priority(2)
        .mount(&server)
        .await;
    server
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

async fn request_count(server: &MockServer) -> usize {
    server
        .received_requests()
        .await
        .expect("recording is on")
        .len()
}

/// A builder whose HTTP client sets no timers of its own. With time paused,
/// the Tokio clock jumps to the next timer whenever the test is only
/// waiting for the network, so reqwest's default 90-second idle-connection
/// timer would be added to the elapsed time these tests measure.
fn builder(server: &MockServer) -> ClientBuilder {
    Client::builder()
        .base_url(server.uri())
        .http_client(client_without_timers())
}

fn retrying_client(server: &MockServer, policy: RetryPolicy) -> Client {
    builder(server).retry(policy).build()
}

#[tokio::test(start_paused = true)]
async fn the_default_client_returns_a_429_at_once_after_one_request() {
    let server = server_failing(1, rate_limited("2"), manifest()).await;
    let client = builder(&server).build();
    let started = Instant::now();

    let error = client.manifest().await.expect_err("a 429 is an error");

    let problem = error.api().expect("an API error");
    assert_eq!(problem.code, ErrorCode::RateLimited);
    assert_eq!(problem.retry_after, Some(Duration::from_secs(2)));
    assert_eq!(request_count(&server).await, 1);
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[tokio::test(start_paused = true)]
async fn a_429_is_retried_after_waiting_for_retry_after() {
    let server = server_failing(1, rate_limited("2"), manifest()).await;
    let client = retrying_client(&server, RetryPolicy::new(3));
    let started = Instant::now();

    let response = client.manifest().await.expect("the retry succeeds");

    assert_eq!(response.release, "r1797556484-e85ff0bde96f4bb4");
    assert_eq!(request_count(&server).await, 2);
    let waited = started.elapsed();
    assert!(waited >= Duration::from_secs(2), "waited only {waited:?}");
    assert!(waited < Duration::from_secs(3), "waited {waited:?}");
}

#[tokio::test(start_paused = true)]
async fn the_last_error_is_returned_once_the_attempts_run_out() {
    let server = server_answering(rate_limited("1")).await;
    let client = retrying_client(&server, RetryPolicy::new(3));
    let started = Instant::now();

    let error = client.manifest().await.expect_err("every attempt fails");

    assert_eq!(request_count(&server).await, 3);
    let problem = error.api().expect("an API error");
    assert_eq!(problem.code, ErrorCode::RateLimited);
    assert_eq!(problem.status, 429);
    assert_eq!(problem.detail, "Too many requests. Retry in 60 seconds.");
    assert_eq!(error.retry_after(), Some(Duration::from_secs(1)));
    // Two waits between three attempts, and none after the last.
    let waited = started.elapsed();
    assert!(waited >= Duration::from_secs(2), "waited only {waited:?}");
    assert!(waited < Duration::from_secs(3), "waited {waited:?}");
}

/// The body is hand-written: the `stats_pending` example from the API's
/// errors page.
#[tokio::test(start_paused = true)]
async fn an_error_flagged_retryable_is_retried_after_a_short_backoff() {
    let server = server_failing(
        1,
        ResponseTemplate::new(503).set_body_raw(STATS_PENDING, PROBLEM_JSON),
        manifest(),
    )
    .await;
    let client = retrying_client(&server, RetryPolicy::new(2));
    let started = Instant::now();

    let response = client.manifest().await.expect("the retry succeeds");

    assert_eq!(response.release, "r1797556484-e85ff0bde96f4bb4");
    assert_eq!(request_count(&server).await, 2);
    // No Retry-After came with the 503, so the wait is the default backoff.
    let waited = started.elapsed();
    assert!(waited >= Duration::from_millis(500), "waited {waited:?}");
    assert!(waited < Duration::from_secs(1), "waited {waited:?}");
}

#[tokio::test(start_paused = true)]
async fn not_found_is_never_retried() {
    let server =
        server_answering(ResponseTemplate::new(404).set_body_raw(NOT_FOUND, PROBLEM_JSON)).await;
    let client = retrying_client(&server, RetryPolicy::new(5));
    let started = Instant::now();

    let error = client.manifest().await.expect_err("a 404 is an error");

    assert_eq!(
        error.api().map(|problem| &problem.code),
        Some(&ErrorCode::NotFound)
    );
    assert_eq!(request_count(&server).await, 1);
    assert_eq!(started.elapsed(), Duration::ZERO);
}

#[tokio::test(start_paused = true)]
async fn an_invalid_parameter_is_never_retried() {
    let server =
        server_answering(ResponseTemplate::new(400).set_body_raw(INVALID_PARAMETER, PROBLEM_JSON))
            .await;
    let client = retrying_client(&server, RetryPolicy::new(5));

    let error = client.manifest().await.expect_err("a 400 is an error");

    assert_eq!(
        error.api().map(|problem| &problem.code),
        Some(&ErrorCode::InvalidParameter)
    );
    assert_eq!(request_count(&server).await, 1);
}

/// The body is hand-written: the `internal` example from the API's OpenAPI
/// document, which is not flagged retryable.
#[tokio::test(start_paused = true)]
async fn an_internal_error_not_flagged_retryable_is_not_retried() {
    let server =
        server_answering(ResponseTemplate::new(500).set_body_raw(INTERNAL, PROBLEM_JSON)).await;
    let client = retrying_client(&server, RetryPolicy::new(5));

    let error = client.manifest().await.expect_err("a 500 is an error");

    assert_eq!(
        error.api().map(|problem| &problem.code),
        Some(&ErrorCode::Internal)
    );
    assert_eq!(request_count(&server).await, 1);
}

/// The body is hand-written: a gateway's HTML page instead of the API's
/// problem body.
#[tokio::test(start_paused = true)]
async fn a_bad_gateway_without_a_problem_body_is_retried() {
    let server = server_failing(
        2,
        ResponseTemplate::new(502).set_body_raw("<html><h1>Bad gateway</h1></html>", "text/html"),
        manifest(),
    )
    .await;
    let client = retrying_client(&server, RetryPolicy::new(3));

    client.manifest().await.expect("the third attempt succeeds");

    assert_eq!(request_count(&server).await, 3);
}

/// The body is hand-written, as above.
#[tokio::test(start_paused = true)]
async fn a_server_error_without_a_problem_body_is_not_retried() {
    let server =
        server_answering(ResponseTemplate::new(500).set_body_raw("<html>oops</html>", "text/html"))
            .await;
    let client = retrying_client(&server, RetryPolicy::new(3));

    let error = client.manifest().await.expect_err("a 500 is an error");

    assert_eq!(error.api().map(|problem| problem.status), Some(500));
    assert_eq!(request_count(&server).await, 1);
}

#[tokio::test(start_paused = true)]
async fn a_success_that_cannot_be_decoded_is_not_retried() {
    let server = server_answering(
        ResponseTemplate::new(200).set_body_raw("<html>maintenance</html>", "text/html"),
    )
    .await;
    let client = retrying_client(&server, RetryPolicy::new(3));

    let error = client
        .manifest()
        .await
        .expect_err("HTML is not the manifest");

    assert!(matches!(error, Error::Decode(_)), "{error:?}");
    assert_eq!(request_count(&server).await, 1);
}

#[tokio::test(start_paused = true)]
async fn the_backoff_doubles_before_each_retry() {
    let server = server_answering(ResponseTemplate::new(503)).await;
    let policy = RetryPolicy::new(4).backoff(Duration::from_secs(1));
    let client = retrying_client(&server, policy);
    let started = Instant::now();

    let error = client.manifest().await.expect_err("every attempt fails");

    assert_eq!(error.api().map(|problem| problem.status), Some(503));
    assert_eq!(request_count(&server).await, 4);
    // 1 s + 2 s + 4 s.
    let waited = started.elapsed();
    assert!(waited >= Duration::from_secs(7), "waited only {waited:?}");
    assert!(waited < Duration::from_secs(8), "waited {waited:?}");
}

#[tokio::test(start_paused = true)]
async fn the_backoff_is_shortened_to_the_maximum_wait() {
    let server = server_answering(ResponseTemplate::new(503)).await;
    let policy = RetryPolicy::new(4)
        .backoff(Duration::from_secs(1))
        .max_wait(Duration::from_millis(1500));
    let client = retrying_client(&server, policy);
    let started = Instant::now();

    client.manifest().await.expect_err("every attempt fails");

    assert_eq!(request_count(&server).await, 4);
    // 1 s + 1.5 s + 1.5 s.
    let waited = started.elapsed();
    assert!(waited >= Duration::from_secs(4), "waited only {waited:?}");
    assert!(waited < Duration::from_secs(5), "waited {waited:?}");
}

#[tokio::test(start_paused = true)]
async fn a_retry_after_longer_than_the_maximum_wait_is_returned_instead_of_waited_for() {
    let server = server_failing(1, rate_limited("3600"), manifest()).await;
    let policy = RetryPolicy::new(3).max_wait(Duration::from_secs(30));
    let client = retrying_client(&server, policy);
    let started = Instant::now();

    let error = client.manifest().await.expect_err("the wait is too long");

    assert_eq!(error.retry_after(), Some(Duration::from_secs(3600)));
    assert_eq!(request_count(&server).await, 1);
    assert_eq!(started.elapsed(), Duration::ZERO);
}

#[tokio::test(start_paused = true)]
async fn a_retry_after_equal_to_the_maximum_wait_is_waited_for() {
    let server = server_failing(1, rate_limited("60"), manifest()).await;
    let client = retrying_client(&server, RetryPolicy::new(2));
    let started = Instant::now();

    client.manifest().await.expect("the retry succeeds");

    assert_eq!(request_count(&server).await, 2);
    assert!(started.elapsed() >= Duration::from_secs(60));
}

#[tokio::test(start_paused = true)]
async fn a_policy_of_one_attempt_or_none_makes_one_request() {
    for max_attempts in [0, 1] {
        let server = server_failing(1, rate_limited("1"), manifest()).await;
        let client = retrying_client(&server, RetryPolicy::new(max_attempts));

        client.manifest().await.expect_err("there is no retry");

        assert_eq!(request_count(&server).await, 1);
    }
}

#[tokio::test(start_paused = true)]
async fn a_conditional_request_is_retried_and_keeps_its_etag() {
    let server = server_failing(
        1,
        rate_limited("1"),
        ResponseTemplate::new(304).insert_header("ETag", ETAG),
    )
    .await;
    let client = retrying_client(&server, RetryPolicy::new(2));

    let outcome = client
        .manifest()
        .if_none_match(ETAG)
        .await
        .expect("the retry is answered");

    assert!(
        matches!(outcome, Revalidated::NotModified(_)),
        "{outcome:?}"
    );
    let requests = server.received_requests().await.expect("recording is on");
    assert_eq!(requests.len(), 2);
    for request in &requests {
        let sent = request.headers.get("if-none-match");
        assert_eq!(sent.and_then(|value| value.to_str().ok()), Some(ETAG));
    }
}

#[tokio::test(start_paused = true)]
async fn a_conditional_request_without_a_policy_is_not_retried() {
    let server = server_failing(1, rate_limited("1"), ResponseTemplate::new(304)).await;
    let client = builder(&server).build();

    let error = client
        .manifest()
        .if_none_match(ETAG)
        .await
        .expect_err("a 429 is an error");

    assert_eq!(error.retry_after(), Some(Duration::from_secs(1)));
    assert_eq!(request_count(&server).await, 1);
}

/// The image is the synthetic PNG the media tests use, not game art.
#[tokio::test(start_paused = true)]
async fn a_media_download_is_retried() {
    let server = server_failing(
        1,
        rate_limited("2"),
        ResponseTemplate::new(200).set_body_raw(ICON, "image/png"),
    )
    .await;
    let client = retrying_client(&server, RetryPolicy::new(2));
    let url = format!("{}{ICON_PATH}", server.uri());
    let started = Instant::now();

    let media = client.media(&url).await.expect("the retry succeeds");

    assert_eq!(media.bytes, ICON);
    let requests = server.received_requests().await.expect("recording is on");
    assert_eq!(requests.len(), 2);
    assert!(
        requests
            .iter()
            .all(|request| request.url.path() == ICON_PATH)
    );
    assert!(started.elapsed() >= Duration::from_secs(2));
}

#[tokio::test(start_paused = true)]
async fn a_media_download_without_a_policy_is_not_retried() {
    let server = server_failing(
        1,
        rate_limited("2"),
        ResponseTemplate::new(200).set_body_raw(ICON, "image/png"),
    )
    .await;
    let client = builder(&server).build();

    let error = client
        .media(format!("{}{ICON_PATH}", server.uri()))
        .await
        .expect_err("a 429 is an error");

    assert_eq!(error.retry_after(), Some(Duration::from_secs(2)));
    assert_eq!(request_count(&server).await, 1);
}

#[tokio::test(start_paused = true)]
async fn a_conditional_media_download_is_retried_and_keeps_its_etag() {
    let server = server_failing(
        1,
        ResponseTemplate::new(503),
        ResponseTemplate::new(304).insert_header("ETag", ETAG),
    )
    .await;
    let client = retrying_client(&server, RetryPolicy::new(2));

    let outcome = client
        .media(format!("{}{ICON_PATH}", server.uri()))
        .if_none_match(ETAG)
        .await
        .expect("the retry is answered");

    assert!(
        matches!(outcome, MediaRevalidated::NotModified(_)),
        "{outcome:?}"
    );
    let requests = server.received_requests().await.expect("recording is on");
    assert_eq!(requests.len(), 2);
    for request in &requests {
        let sent = request.headers.get("if-none-match");
        assert_eq!(sent.and_then(|value| value.to_str().ok()), Some(ETAG));
    }
}

#[tokio::test(start_paused = true)]
async fn a_media_not_found_is_not_retried() {
    let server =
        server_answering(ResponseTemplate::new(404).set_body_raw(NOT_FOUND, PROBLEM_JSON)).await;
    let client = retrying_client(&server, RetryPolicy::new(3));

    let error = client
        .media(format!("{}{ICON_PATH}", server.uri()))
        .await
        .expect_err("a 404 is an error");

    assert_eq!(error.api().map(|problem| problem.status), Some(404));
    assert_eq!(request_count(&server).await, 1);
}

/// A listener that accepts every connection and closes it without
/// answering, counting the connections. Returns its base URL and the count.
async fn server_hanging_up() -> (String, Arc<AtomicUsize>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a free port");
    let address = listener.local_addr().expect("a local address");
    let connections = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&connections);
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            counter.fetch_add(1, Ordering::SeqCst);
            drop(stream);
        }
    });
    (format!("http://{address}"), connections)
}

fn client_without_timers() -> reqwest::Client {
    reqwest::Client::builder()
        .pool_idle_timeout(None)
        .build()
        .expect("a reqwest client")
}

#[tokio::test(start_paused = true)]
async fn a_dropped_connection_is_retried_up_to_the_maximum() {
    let (base_url, connections) = server_hanging_up().await;
    let client = Client::builder()
        .base_url(base_url)
        .http_client(client_without_timers())
        .retry(RetryPolicy::new(3))
        .build();

    let error = client.manifest().await.expect_err("nothing ever answers");

    assert!(matches!(error, Error::Transport(_)), "{error:?}");
    assert_eq!(connections.load(Ordering::SeqCst), 3);
}

#[tokio::test(start_paused = true)]
async fn a_dropped_connection_is_not_retried_without_a_policy() {
    let (base_url, connections) = server_hanging_up().await;
    let client = Client::builder()
        .base_url(base_url)
        .http_client(client_without_timers())
        .build();

    let error = client.manifest().await.expect_err("nothing answers");

    assert!(matches!(error, Error::Transport(_)), "{error:?}");
    assert_eq!(connections.load(Ordering::SeqCst), 1);
}

#[tokio::test(start_paused = true)]
async fn a_refused_connection_is_retried() {
    // Bind a port and release it, so that nothing is listening there.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port");
    let address = listener.local_addr().expect("a local address");
    drop(listener);
    let client = Client::builder()
        .base_url(format!("http://{address}"))
        .http_client(client_without_timers())
        .retry(RetryPolicy::new(2).backoff(Duration::from_secs(5)))
        .build();
    let started = Instant::now();

    let error = client.manifest().await.expect_err("nothing is listening");

    match error {
        Error::Transport(source) => assert!(source.is_connect(), "{source:?}"),
        other => panic!("expected a transport error, got {other:?}"),
    }
    // There is no server to count requests, so the one backoff between two
    // attempts is the evidence of the retry.
    let waited = started.elapsed();
    assert!(waited >= Duration::from_secs(5), "waited only {waited:?}");
    assert!(waited < Duration::from_secs(10), "waited {waited:?}");
}

#[tokio::test(start_paused = true)]
async fn a_url_that_cannot_be_used_is_not_retried() {
    let client = Client::builder()
        .http_client(client_without_timers())
        .retry(RetryPolicy::new(3).backoff(Duration::from_secs(5)))
        .build();
    let started = Instant::now();

    let error = client
        .media("not an absolute url")
        .await
        .expect_err("the URL is unusable");

    assert!(matches!(error, Error::Transport(_)), "{error:?}");
    // No backoff was waited, so there was no second attempt.
    assert_eq!(started.elapsed(), Duration::ZERO);
}

/// Time is not paused here: a paused clock would jump straight to the
/// request timeout while the client waits for the network. The waits are a
/// 100 ms timeout and a 10 ms backoff instead.
#[tokio::test]
async fn a_request_that_times_out_is_retried() {
    let server = server_failing(1, manifest().set_delay(Duration::from_secs(30)), manifest()).await;
    let http = reqwest::Client::builder()
        .timeout(Duration::from_millis(100))
        .build()
        .expect("a reqwest client");
    let client = Client::builder()
        .base_url(server.uri())
        .http_client(http)
        .retry(RetryPolicy::new(2).backoff(Duration::from_millis(10)))
        .build();

    let response = client.manifest().await.expect("the retry succeeds");

    assert_eq!(response.release, "r1797556484-e85ff0bde96f4bb4");
    assert_eq!(request_count(&server).await, 2);
}

/// A listener that answers every request with a success whose body breaks
/// off: it promises more bytes than it sends, then closes the connection.
/// Returns its base URL and the count of requests answered.
async fn server_breaking_off() -> (String, Arc<AtomicUsize>) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a free port");
    let address = listener.local_addr().expect("a local address");
    let answered = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&answered);
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let mut request = Vec::new();
            let mut chunk = [0; 1024];
            while !request.windows(4).any(|end| end == b"\r\n\r\n") {
                match stream.read(&mut chunk).await {
                    Ok(read) if read > 0 => request.extend_from_slice(&chunk[..read]),
                    _ => break,
                }
            }
            counter.fetch_add(1, Ordering::SeqCst);
            let answer = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 1000\r\n\r\n{\"data\":";
            // The client may already be gone; the test asserts on its side.
            let _ = stream.write_all(answer).await;
            let _ = stream.shutdown().await;
        }
    });
    (format!("http://{address}"), answered)
}

fn client_of_broken_server(base_url: &str) -> ClientBuilder {
    Client::builder()
        .base_url(base_url)
        .http_client(client_without_timers())
}

#[tokio::test(start_paused = true)]
async fn a_body_that_breaks_off_is_retried_up_to_the_maximum() {
    let (base_url, answered) = server_breaking_off().await;
    let client = client_of_broken_server(&base_url)
        .retry(RetryPolicy::new(3))
        .build();

    let error = client.manifest().await.expect_err("no body is complete");

    assert!(matches!(error, Error::Transport(_)), "{error:?}");
    assert_eq!(answered.load(Ordering::SeqCst), 3);
}

#[tokio::test(start_paused = true)]
async fn a_body_that_breaks_off_is_a_transport_error_without_a_policy() {
    let (base_url, answered) = server_breaking_off().await;
    let client = client_of_broken_server(&base_url).build();

    let error = client.manifest().await.expect_err("the body is incomplete");

    assert!(matches!(error, Error::Transport(_)), "{error:?}");
    assert_eq!(answered.load(Ordering::SeqCst), 1);
}

#[tokio::test(start_paused = true)]
async fn an_api_catalogue_that_breaks_off_is_retried() {
    let (base_url, answered) = server_breaking_off().await;
    let client = client_of_broken_server(&base_url)
        .retry(RetryPolicy::new(2))
        .build();

    let error = client.api_catalog().await.expect_err("no body is complete");

    assert!(matches!(error, Error::Transport(_)), "{error:?}");
    assert_eq!(answered.load(Ordering::SeqCst), 2);
}

#[tokio::test(start_paused = true)]
async fn a_media_download_that_breaks_off_is_retried() {
    let (base_url, answered) = server_breaking_off().await;
    let client = client_of_broken_server(&base_url)
        .retry(RetryPolicy::new(2))
        .build();

    let error = client
        .media(format!("{base_url}{ICON_PATH}"))
        .await
        .expect_err("no body is complete");

    assert!(matches!(error, Error::Transport(_)), "{error:?}");
    assert_eq!(answered.load(Ordering::SeqCst), 2);
}

#[tokio::test(start_paused = true)]
async fn a_feedback_receipt_that_breaks_off_is_not_retried() {
    let (base_url, answered) = server_breaking_off().await;
    let client = client_of_broken_server(&base_url)
        .retry(RetryPolicy::new(3))
        .build();
    let report = FeedbackReport::new(FeedbackCategory::WrongData, "Win rate looks too high");

    let error = client
        .feedback(report)
        .await
        .expect_err("the receipt is incomplete");

    assert!(matches!(error, Error::Transport(_)), "{error:?}");
    assert_eq!(answered.load(Ordering::SeqCst), 1);
}

/// JSON that ends too early in a body that arrived whole would be the same
/// again, so it is not mistaken for a body that broke off.
#[tokio::test(start_paused = true)]
async fn a_complete_body_of_truncated_json_is_not_retried() {
    let server =
        server_answering(ResponseTemplate::new(200).set_body_raw("{\"data\":", "application/json"))
            .await;
    let client = retrying_client(&server, RetryPolicy::new(3));

    let error = client.manifest().await.expect_err("the JSON is cut short");

    assert!(matches!(error, Error::Decode(_)), "{error:?}");
    assert_eq!(request_count(&server).await, 1);
}
