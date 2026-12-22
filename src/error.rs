use std::fmt;
use std::time::Duration;

use reqwest::StatusCode;
use reqwest::header::{HeaderMap, RETRY_AFTER};
use serde::{Deserialize, Serialize};

/// Anything that can go wrong while talking to the SmiteBrain API.
///
/// There are three families, so that "the network is down" can be told from
/// "the API said no":
///
/// - [`Api`](Self::Api): the API answered with a non-success status. The
///   [`ApiError`] inside says which problem it was and what to try next.
/// - [`Transport`](Self::Transport): no usable answer arrived at all.
/// - [`Decode`](Self::Decode): a success answer arrived but was not the JSON
///   this crate expects.
///
/// A `304 Not Modified` is not an error: see
/// [`Revalidated`](crate::Revalidated).
///
/// ```no_run
/// # async fn run() {
/// use smitebrain_api::{Client, Error, ErrorCode, GodsOptions};
///
/// let client = Client::new();
/// let options = GodsOptions::new().release("r1797556484-e85ff0bde96f4bb4");
/// match client.gods(options).await {
///     Ok(gods) => println!("{} gods", gods.data.len()),
///     Err(Error::Api(problem)) => match &problem.code {
///         ErrorCode::ReleaseExpired => println!("stale pin: read the manifest again"),
///         ErrorCode::RateLimited => println!("wait {:?}", problem.retry_after),
///         _ if problem.retryable => println!("try again later: {}", problem.detail),
///         _ => println!("the API said no: {problem}"),
///     },
///     Err(Error::Transport(source)) => println!("could not reach the API: {source}"),
///     Err(other) => println!("{other}"),
/// }
/// # }
/// ```
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The request could not be sent or the response body could not be read.
    #[error("request to the SmiteBrain API failed: {0}")]
    Transport(#[source] reqwest::Error),

    /// The API answered with a non-success HTTP status. This includes rate
    /// limiting: a 429 has the code [`ErrorCode::RateLimited`] and carries
    /// the wait the API asked for in [`ApiError::retry_after`].
    #[error("the SmiteBrain API answered with an error: {0}")]
    Api(Box<ApiError>),

    /// The response arrived but was not the JSON this crate expects.
    #[error("could not decode the SmiteBrain API response: {0}")]
    Decode(#[source] reqwest::Error),

    /// A feedback report broke one of the API's limits, so nothing was
    /// sent.
    #[error("the feedback report was not sent: {0}")]
    InvalidFeedback(#[source] crate::FeedbackError),
}

impl Error {
    /// The API's description of the problem, if this is an
    /// [`Api`](Self::Api) error.
    ///
    /// ```no_run
    /// # async fn run() {
    /// use smitebrain_api::{Client, ErrorCode};
    ///
    /// if let Err(error) = Client::new().manifest().await {
    ///     match error.api() {
    ///         Some(problem) if problem.code == ErrorCode::Internal => {
    ///             println!("the API is having trouble: {}", problem.detail);
    ///         }
    ///         Some(problem) => println!("HTTP {}: {}", problem.status, problem.detail),
    ///         None => println!("no answer from the API: {error}"),
    ///     }
    /// }
    /// # }
    /// ```
    pub fn api(&self) -> Option<&ApiError> {
        match self {
            Self::Api(error) => Some(error),
            _ => None,
        }
    }

    /// How long the API asked the caller to wait before trying again, if
    /// this is an [`Api`](Self::Api) error that came with a `Retry-After`
    /// header. Shorthand for [`ApiError::retry_after`].
    ///
    /// ```no_run
    /// # async fn run() {
    /// use smitebrain_api::Client;
    ///
    /// if let Err(error) = Client::new().manifest().await {
    ///     if let Some(wait) = error.retry_after() {
    ///         println!("rate limited: wait {} seconds", wait.as_secs());
    ///     }
    /// }
    /// # }
    /// ```
    pub fn retry_after(&self) -> Option<Duration> {
        self.api().and_then(|error| error.retry_after)
    }

    /// Sort a failure to read a success body as JSON: a body that broke off
    /// is a transport error, one that arrived whole but does not fit is a
    /// decode error.
    ///
    /// [`reqwest::Error::is_decode`] is true for both, so what tells them
    /// apart is whether the JSON parser is the cause.
    pub(crate) fn from_json_body(error: reqwest::Error) -> Self {
        let parsed = std::error::Error::source(&error)
            .is_some_and(|source| source.is::<serde_json::Error>());
        if parsed {
            Self::Decode(error)
        } else {
            Self::Transport(error)
        }
    }

    /// Turn a non-success response into an [`Api`](Self::Api) error.
    pub(crate) async fn from_response(response: reqwest::Response) -> Self {
        let status = response.status();
        let retry_after = retry_after(response.headers());
        // A body that cannot be read or is not the API's problem shape still
        // leaves the status, which is reported on its own.
        let api = match response.json::<Problem>().await {
            Ok(problem) => ApiError {
                code: problem.code,
                title: problem.title,
                status: status.as_u16(),
                detail: problem.detail,
                retryable: problem.retryable,
                invalid_params: problem.invalid_params,
                suggestions: problem.suggestions,
                problem_type: problem.problem_type,
                retry_after,
            },
            Err(_) => ApiError::from_status(status, retry_after),
        };
        Self::Api(Box::new(api))
    }
}

/// A non-success answer from the API.
///
/// The API describes each problem as an `application/problem+json` body, and
/// this is that body plus the HTTP status and the `Retry-After` header.
/// Branch on [`code`](Self::code) and show [`detail`](Self::detail), which
/// says what went wrong and what to try next.
///
/// A non-success response without such a body, for example an HTML page from
/// a gateway in front of the API, is reported too: `status` and
/// `retry_after` are set from the response, `title` is the standard name of
/// the status, `problem_type` is `None`, and `code` is
/// [`ErrorCode::Unknown`] holding an empty string, except that a 429 is
/// always [`ErrorCode::RateLimited`]. `retryable` is then `true` for 429,
/// 502, 503 and 504 only.
///
/// It can be cloned and serialized, unlike [`Error`] as a whole.
///
/// ```no_run
/// # async fn run() {
/// use smitebrain_api::{Client, Error, GodStatsOptions, Rank};
///
/// let client = Client::new();
/// if let Err(Error::Api(problem)) = client.god_stats(Rank::Master, GodStatsOptions::default()).await {
///     println!("{} (HTTP {}): {}", problem.title, problem.status, problem.detail);
///     for param in &problem.invalid_params {
///         println!("  {} is {:?}", param.name, param.reason);
///     }
///     for suggestion in &problem.suggestions {
///         println!("  did you mean {} ({})?", suggestion.name, suggestion.id);
///     }
/// }
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ApiError {
    /// Which problem this is. Branch on this.
    pub code: ErrorCode,
    /// A short title for the problem, such as `"Invalid parameter"`.
    pub title: String,
    /// The HTTP status of the response, such as `400`.
    pub status: u16,
    /// What went wrong and what to try next, in a sentence or two.
    pub detail: String,
    /// Whether waiting and sending the same request again can help.
    pub retryable: bool,
    /// The request parameters the API rejected, if the problem was with
    /// parameters. A stats-pending error can name `window` here, with the
    /// windows that are ready in [`InvalidParam::allowed`].
    #[serde(default)]
    pub invalid_params: Vec<InvalidParam>,
    /// Catalogue records with names close to one that matched nothing.
    #[serde(default)]
    pub suggestions: Vec<Suggestion>,
    /// The URI identifying the kind of problem, which is a link to its
    /// documentation, or `None` if the response had no problem body.
    #[serde(default)]
    pub problem_type: Option<String>,
    /// How long the API asked the caller to wait before trying again: the
    /// `Retry-After` header, which the API sends as whole seconds. `None` if
    /// the header was absent or was not a whole number of seconds (the
    /// HTTP-date form is not read).
    #[serde(default)]
    pub retry_after: Option<Duration>,
}

impl ApiError {
    /// The error for a non-success response that has no problem body.
    fn from_status(status: StatusCode, retry_after: Option<Duration>) -> Self {
        let code = if status == StatusCode::TOO_MANY_REQUESTS {
            ErrorCode::RateLimited
        } else {
            ErrorCode::Unknown(String::new())
        };
        Self {
            code,
            title: status.canonical_reason().unwrap_or("HTTP error").to_owned(),
            status: status.as_u16(),
            detail: String::new(),
            retryable: matches!(
                status,
                StatusCode::TOO_MANY_REQUESTS
                    | StatusCode::BAD_GATEWAY
                    | StatusCode::SERVICE_UNAVAILABLE
                    | StatusCode::GATEWAY_TIMEOUT
            ),
            invalid_params: Vec::new(),
            suggestions: Vec::new(),
            problem_type: None,
            retry_after,
        }
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (HTTP {}", self.title, self.status)?;
        let code = self.code.as_str();
        if !code.is_empty() {
            write!(f, ", {code}")?;
        }
        f.write_str(")")?;
        if !self.detail.is_empty() {
            write!(f, ": {}", self.detail)?;
        }
        Ok(())
    }
}

impl std::error::Error for ApiError {}

/// The stable code the API gives each kind of problem.
///
/// ```
/// use smitebrain_api::ErrorCode;
///
/// assert_eq!(ErrorCode::ReleaseExpired.as_str(), "release_expired");
/// assert_eq!(ErrorCode::ReleaseExpired.to_string(), "release_expired");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ErrorCode {
    /// `missing_parameter` (400): a required parameter was not sent.
    MissingParameter,
    /// `invalid_parameter` (400): a parameter had a value the API does not
    /// accept, or was sent more than once. A malformed release ID is
    /// reported this way too.
    InvalidParameter,
    /// `unknown_parameter` (400): the route does not take a parameter that
    /// was sent.
    UnknownParameter,
    /// `not_found` (404): no matching route, record, document or image.
    NotFound,
    /// `unknown_release` (404): the pinned release ID is newer than the
    /// current release. Read the manifest for the current one.
    UnknownRelease,
    /// `method_not_allowed` (405): the route exists but does not accept the
    /// HTTP method.
    MethodNotAllowed,
    /// `release_expired` (410): the pinned release is no longer served. Read
    /// the manifest for the current one.
    ReleaseExpired,
    /// `rate_limited` (429): too many requests. Wait for
    /// [`ApiError::retry_after`] before trying again.
    RateLimited,
    /// `internal` (500): the API could not complete the request.
    Internal,
    /// `stats_pending` (503): the stats window has not been published yet.
    /// Choose another window or wait and try again.
    StatsPending,
    /// `builds_pending` (503): recent builds have not been published yet.
    BuildsPending,
    /// A code this version of the crate does not know, as the API sent it.
    /// It is empty when the response had no problem body at all.
    #[serde(untagged)]
    Unknown(String),
}

impl ErrorCode {
    /// The code as the API spells it, such as `"rate_limited"`.
    ///
    /// ```
    /// assert_eq!(smitebrain_api::ErrorCode::NotFound.as_str(), "not_found");
    /// ```
    pub fn as_str(&self) -> &str {
        match self {
            Self::MissingParameter => "missing_parameter",
            Self::InvalidParameter => "invalid_parameter",
            Self::UnknownParameter => "unknown_parameter",
            Self::NotFound => "not_found",
            Self::UnknownRelease => "unknown_release",
            Self::MethodNotAllowed => "method_not_allowed",
            Self::ReleaseExpired => "release_expired",
            Self::RateLimited => "rate_limited",
            Self::Internal => "internal",
            Self::StatsPending => "stats_pending",
            Self::BuildsPending => "builds_pending",
            Self::Unknown(code) => code,
        }
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One request parameter the API rejected, from
/// [`ApiError::invalid_params`].
///
/// ```no_run
/// # fn show(problem: &smitebrain_api::ApiError) {
/// for param in &problem.invalid_params {
///     if let Some(allowed) = &param.allowed {
///         println!("{} must be one of {}", param.name, allowed.join(", "));
///     }
///     if let Some(expected) = &param.expected {
///         println!("{} must be {expected}", param.name);
///     }
/// }
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct InvalidParam {
    /// The parameter's name as it appears in the query string, such as
    /// `"minGames"`.
    pub name: String,
    /// Why the parameter was rejected.
    pub reason: InvalidParamReason,
    /// The values the parameter accepts, when they are a closed list.
    #[serde(default)]
    pub allowed: Option<Vec<String>>,
    /// The format or range the value must have, such as
    /// `"a whole number from 1 to 500"`.
    #[serde(default)]
    pub expected: Option<String>,
    /// For an unknown parameter, the parameter names the route does accept.
    /// An empty list means the route takes no query parameters.
    #[serde(default)]
    pub accepted: Option<Vec<String>>,
}

/// Why the API rejected a request parameter.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum InvalidParamReason {
    /// A required parameter was not sent.
    Missing,
    /// The value is not one the API accepts.
    Invalid,
    /// The route does not take this parameter.
    Unknown,
    /// The parameter was sent more than once.
    Repeated,
    /// A reason this version of the crate does not know, as the API sent it.
    /// (Named `Other` because `Unknown` is one of the API's own reasons.)
    #[serde(untagged)]
    Other(String),
}

/// A catalogue record the API suggests for a name that matched nothing,
/// from [`ApiError::suggestions`].
///
/// ```no_run
/// # fn show(problem: &smitebrain_api::ApiError) {
/// for suggestion in &problem.suggestions {
///     println!("did you mean {} ({})?", suggestion.name, suggestion.id);
/// }
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Suggestion {
    /// The record's ID, such as `"god_18"`, `"item_2"` or `"aspect_7"`.
    pub id: String,
    /// The record's current URL slug, such as `"achilles"`.
    pub slug: String,
    /// The record's display name.
    pub name: String,
    /// What kind of record it is. Sent as `type`, and only when the name
    /// was ambiguous.
    #[serde(default, rename = "type")]
    pub kind: Option<SuggestionType>,
    /// The record's shop tier, if it has one. Only sent when the name was
    /// ambiguous.
    #[serde(default)]
    pub tier: Option<u32>,
    /// Short catalogue text for the record. Only sent when the name was
    /// ambiguous.
    #[serde(default)]
    pub summary: Option<String>,
    /// For an aspect, the ID of the god it belongs to. Only sent when the
    /// name was ambiguous.
    #[serde(default)]
    pub god: Option<String>,
}

/// The kind of catalogue record a [`Suggestion`] points at.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum SuggestionType {
    /// A god.
    God,
    /// A shop item.
    Item,
    /// A starter item.
    Starter,
    /// A relic.
    Relic,
    /// A curio.
    Curio,
    /// A consumable.
    Consumable,
    /// An item that belongs to one god.
    GodItem,
    /// A god's aspect.
    Aspect,
    /// A kind this version of the crate does not know, as the API sent it.
    #[serde(untagged)]
    Unknown(String),
}

/// The API's `application/problem+json` body. `code` is what marks a body as
/// one; the HTTP status is read from the response, not from here.
#[derive(Deserialize)]
struct Problem {
    code: ErrorCode,
    #[serde(default)]
    title: String,
    #[serde(default)]
    detail: String,
    #[serde(default)]
    retryable: bool,
    #[serde(default, rename = "invalidParams")]
    invalid_params: Vec<InvalidParam>,
    #[serde(default)]
    suggestions: Vec<Suggestion>,
    #[serde(default, rename = "type")]
    problem_type: Option<String>,
}

/// `Retry-After` as whole seconds, the form the API documents. The HTTP-date
/// form is not read.
fn retry_after(headers: &HeaderMap) -> Option<Duration> {
    let seconds = headers
        .get(RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()?;
    Some(Duration::from_secs(seconds))
}
