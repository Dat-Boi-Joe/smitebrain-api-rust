use std::time::Duration;

use crate::{Error, ErrorCode};

/// When and how often the client sends a failed request again. Hand one to
/// [`ClientBuilder::retry`](crate::ClientBuilder::retry) to switch automatic
/// retry on; without it the client never retries.
///
/// A policy is bounded: a request is sent at most
/// [`max_attempts`](Self::new) times, and after the last attempt the caller
/// gets that attempt's error exactly as if retry were off.
///
/// # What is retried
///
/// - An [`Error::Api`] that is rate limiting (HTTP 429, code
///   [`ErrorCode::RateLimited`]) or that the API flagged
///   [`retryable`](crate::ApiError::retryable) in its problem body. Today the
///   API documents that flag as `true` for `rate_limited`, `stats_pending`
///   and `builds_pending`.
/// - An [`Error::Api`] without a problem body (for example an HTML page from
///   a gateway in front of the API) with status 429, 502, 503 or 504. The
///   API does not document these; treating them as retryable is this
///   crate's own inference.
/// - An [`Error::Transport`] where no complete answer arrived: the
///   connection could not be made or was dropped, the request timed out,
///   or the body broke off while it was being read. Every request this
///   crate retries is a `GET` that changes nothing, so sending one again is
///   safe. The one request that changes something, a feedback report, is
///   never retried, so that a report cannot be filed twice.
///
/// Nothing else is retried: not an API error flagged `retryable: false`
/// (not found, an invalid parameter, an expired release pin and so on), not
/// an [`Error::Decode`], and not a transport failure that would repeat
/// exactly, namely a URL that cannot be used or a redirect loop. A
/// `304 Not Modified` is not an error and ends the request.
///
/// # How long it waits
///
/// - If the failed response carried a `Retry-After` header, the client
///   waits exactly that long. The API sends it with every 429.
/// - Otherwise it backs off: [`backoff`](Self::backoff) before the second
///   attempt (500 ms by default), then double that before each later one.
///   There is no random jitter.
/// - No single wait is longer than [`max_wait`](Self::max_wait) (60 seconds
///   by default). A backoff is shortened to it. A `Retry-After` longer than
///   it is not shortened, because asking again sooner than the API said
///   would only be refused again: the client stops there and returns the
///   error, whose [`retry_after`](Error::retry_after) says how long to
///   wait.
///
/// So with the defaults, one call waits at most
/// `(max_attempts - 1) * 60` seconds in total, plus the time the requests
/// themselves take.
///
/// Some retryable problems do not clear in seconds: `stats_pending` means a
/// stats window has not been published yet, and stats are recomputed daily.
/// Retrying is harmless there because it is bounded, but expect the error
/// to come back.
///
/// Waiting uses the Tokio timer, so the runtime must have time enabled, as
/// `#[tokio::main]` and `Builder::enable_all` do.
///
/// ```
/// use std::time::Duration;
///
/// use smitebrain_api::{Client, RetryPolicy};
///
/// // Up to three attempts, never waiting more than ten seconds at a time.
/// let policy = RetryPolicy::new(3).max_wait(Duration::from_secs(10));
/// let client = Client::builder().retry(policy).build();
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryPolicy {
    max_attempts: u32,
    max_wait: Duration,
    backoff: Duration,
}

impl RetryPolicy {
    /// A policy that sends each request at most `max_attempts` times: the
    /// first attempt plus up to `max_attempts - 1` retries. `0` is treated
    /// as `1`, which means no retries.
    ///
    /// The other settings start at their defaults: a
    /// [`max_wait`](Self::max_wait) of 60 seconds and a
    /// [`backoff`](Self::backoff) of 500 milliseconds.
    ///
    /// ```
    /// use smitebrain_api::RetryPolicy;
    ///
    /// // The first attempt and up to two retries.
    /// let policy = RetryPolicy::new(3);
    /// ```
    pub fn new(max_attempts: u32) -> Self {
        Self {
            max_attempts: max_attempts.max(1),
            max_wait: Duration::from_secs(60),
            backoff: Duration::from_millis(500),
        }
    }

    /// The longest the client waits before any one retry. The default is 60
    /// seconds, the length of the API's rate-limit window.
    ///
    /// A backoff longer than this is shortened to it. A `Retry-After`
    /// longer than this is not waited for at all: the error is returned to
    /// the caller without another attempt, so that an unexpectedly large
    /// header cannot stall a call.
    ///
    /// ```
    /// use std::time::Duration;
    ///
    /// use smitebrain_api::RetryPolicy;
    ///
    /// // Give up at once if the API asks for more than five seconds.
    /// let policy = RetryPolicy::new(4).max_wait(Duration::from_secs(5));
    /// ```
    pub fn max_wait(mut self, max_wait: Duration) -> Self {
        self.max_wait = max_wait;
        self
    }

    /// The wait before the first retry of a failure that came without a
    /// `Retry-After` header. It doubles before each later retry, up to
    /// [`max_wait`](Self::max_wait). The default is 500 milliseconds.
    ///
    /// ```
    /// use std::time::Duration;
    ///
    /// use smitebrain_api::RetryPolicy;
    ///
    /// // Waits of 1 s, 2 s and 4 s between four attempts.
    /// let policy = RetryPolicy::new(4).backoff(Duration::from_secs(1));
    /// ```
    pub fn backoff(mut self, backoff: Duration) -> Self {
        self.backoff = backoff;
        self
    }

    /// How long to wait before sending again after `error`, when
    /// `retries_so_far` retries have already been made, or `None` if
    /// `error` is not to be retried.
    fn wait_after(&self, error: &Error, retries_so_far: u32) -> Option<Duration> {
        if !is_retryable(error) {
            return None;
        }
        match error.retry_after() {
            Some(asked) => (asked <= self.max_wait).then_some(asked),
            None => {
                let factor = 2u32.saturating_pow(retries_so_far);
                Some(self.backoff.saturating_mul(factor).min(self.max_wait))
            }
        }
    }
}

/// Whether sending the same request again can help.
fn is_retryable(error: &Error) -> bool {
    match error {
        Error::Api(problem) => problem.retryable || problem.code == ErrorCode::RateLimited,
        // What is left out would fail the same way again: a request that
        // could not be built (a bad URL) and a redirect that goes nowhere.
        Error::Transport(source) => {
            source.is_connect()
                || source.is_timeout()
                || source.is_request()
                || source.is_body()
                // What reqwest calls a body that broke off. JSON that does
                // not fit is an `Error::Decode`, so it never gets here.
                || source.is_decode()
        }
        Error::Decode(_) | Error::InvalidFeedback(_) => false,
    }
}

/// Run `attempt` until it succeeds, fails with an error `policy` does not
/// retry, or has been run the policy's maximum number of times. Without a
/// policy it runs once. The last attempt's result is returned as it is.
pub(crate) async fn run<T, F, Fut>(policy: Option<RetryPolicy>, mut attempt: F) -> Result<T, Error>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<T, Error>>,
{
    let mut retries = 0;
    loop {
        let error = match attempt().await {
            Ok(value) => return Ok(value),
            Err(error) => error,
        };
        let Some(policy) = policy else {
            return Err(error);
        };
        if retries + 1 >= policy.max_attempts {
            return Err(error);
        }
        let Some(wait) = policy.wait_after(&error, retries) else {
            return Err(error);
        };
        tokio::time::sleep(wait).await;
        retries += 1;
    }
}
