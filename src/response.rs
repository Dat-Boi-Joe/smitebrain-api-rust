use std::time::Duration;

use reqwest::header::{CACHE_CONTROL, ETAG, HeaderMap};
use serde::{Deserialize, Serialize};

/// A successful API response: the typed data plus what a caller needs to
/// cache and revalidate it. Every data method on [`Client`](crate::Client)
/// returns one.
///
/// This crate caches nothing itself. The wrapper is serializable, so it can
/// be stored as it is.
///
/// ```no_run
/// # async fn run() -> Result<(), smitebrain_api::Error> {
/// use smitebrain_api::{Client, GodsOptions};
///
/// let response = Client::new().gods(GodsOptions::default()).await?;
/// println!("{} gods from release {}", response.data.len(), response.release);
/// if let Some(lifetime) = response.cache_lifetime {
///     println!("fresh for {} seconds", lifetime.as_secs());
/// }
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Response<T> {
    /// The typed response data.
    pub data: T,
    /// ID of the data release the response was computed from, such as
    /// `"r1797556484-e85ff0bde96f4bb4"`. It changes when the data does.
    pub release: String,
    /// The response's `ETag` header, verbatim (quotes included), or `None`
    /// if the server sent none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub etag: Option<String>,
    /// How long the response may be reused without asking the API again,
    /// from the `Cache-Control` header.
    ///
    /// `Some(Duration::ZERO)` means revalidate on every use (the server sent
    /// `no-cache` or `no-store`, as it does for the manifest). `None` means
    /// the server gave no lifetime.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_lifetime: Option<Duration>,
    /// The response's `RateLimit-Policy` header, verbatim (for example
    /// `"120;w=60"`), or `None` if the server sent none. It names the
    /// request limit that applied to the call. The crate does not parse it
    /// and does not throttle itself by it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_limit_policy: Option<String>,
}

impl<T> Response<T> {
    pub(crate) fn new(data: T, release: String, headers: &HeaderMap) -> Self {
        Self {
            data,
            release,
            etag: etag(headers),
            cache_lifetime: cache_lifetime(headers),
            rate_limit_policy: rate_limit_policy(headers),
        }
    }

    /// The same response metadata around different data.
    pub(crate) fn with_data<U>(self, data: U) -> Response<U> {
        Response {
            data,
            release: self.release,
            etag: self.etag,
            cache_lifetime: self.cache_lifetime,
            rate_limit_policy: self.rate_limit_policy,
        }
    }
}

/// The outcome of a conditional request, one made with
/// [`Request::if_none_match`](crate::Request::if_none_match).
///
/// ```no_run
/// # async fn run() -> Result<(), smitebrain_api::Error> {
/// use smitebrain_api::{Client, Revalidated};
///
/// let client = Client::new();
/// let saved_etag = "\"dcdb0b7ded1448b1731aeaf75e0fc40e51ee20785f924d27eabfdf176594cfe8\"";
/// match client.manifest().if_none_match(saved_etag).await? {
///     Revalidated::Fresh(manifest) => {
///         println!("now on release {}, etag {:?}", manifest.release, manifest.etag);
///     }
///     Revalidated::NotModified(_) => println!("nothing changed"),
/// }
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Revalidated<T> {
    /// The data changed, or the `ETag` did not match: here is the current
    /// response, with the `ETag` to send next time.
    Fresh(Response<T>),
    /// The data the `ETag` came with is still current. The API sent no body.
    NotModified(NotModified),
}

/// What the API says when a conditional request finds nothing new (HTTP
/// status 304): no data, only the headers.
///
/// Keep using the data you hold. The API repeats the `ETag` and
/// `Cache-Control` headers on a 304, so the cache lifetime starts again.
///
/// ```no_run
/// # async fn run() -> Result<(), smitebrain_api::Error> {
/// use smitebrain_api::{Client, GodsOptions, Revalidated};
///
/// let client = Client::new();
/// let saved_etag = "\"f2be40597d82375eb10cc89731eddf0a7b929b911613d5c456f2a10d25310b35\"";
/// let outcome = client.gods(GodsOptions::default()).if_none_match(saved_etag).await?;
/// if let Revalidated::NotModified(not_modified) = outcome {
///     println!("etag {:?}", not_modified.etag);
///     if let Some(lifetime) = not_modified.cache_lifetime {
///         println!("fresh for another {} seconds", lifetime.as_secs());
///     }
/// }
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct NotModified {
    /// The `ETag` header of the 304, verbatim (quotes included), or `None`
    /// if the server sent none. The API repeats the one that matched.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub etag: Option<String>,
    /// How long the data you hold may be reused from now without asking
    /// again, from the `Cache-Control` header of the 304. It reads like
    /// [`Response::cache_lifetime`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_lifetime: Option<Duration>,
    /// The `RateLimit-Policy` header of the 304, verbatim, or `None` if the
    /// server sent none. It reads like [`Response::rate_limit_policy`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_limit_policy: Option<String>,
}

impl NotModified {
    pub(crate) fn new(headers: &HeaderMap) -> Self {
        Self {
            etag: etag(headers),
            cache_lifetime: cache_lifetime(headers),
            rate_limit_policy: rate_limit_policy(headers),
        }
    }
}

/// The `RateLimit-Policy` header, verbatim.
pub(crate) fn rate_limit_policy(headers: &HeaderMap) -> Option<String> {
    headers
        .get("ratelimit-policy")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
}

/// The `ETag` header, verbatim.
pub(crate) fn etag(headers: &HeaderMap) -> Option<String> {
    headers
        .get(ETAG)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
}

/// The freshness lifetime a `Cache-Control` header grants a private cache.
pub(crate) fn cache_lifetime(headers: &HeaderMap) -> Option<Duration> {
    let mut max_age = None;
    for value in headers.get_all(CACHE_CONTROL) {
        let Ok(value) = value.to_str() else { continue };
        for directive in value.split(',') {
            let (name, argument) = match directive.split_once('=') {
                Some((name, argument)) => (name.trim(), Some(argument.trim().trim_matches('"'))),
                None => (directive.trim(), None),
            };
            if name.eq_ignore_ascii_case("no-cache") || name.eq_ignore_ascii_case("no-store") {
                return Some(Duration::ZERO);
            }
            if name.eq_ignore_ascii_case("max-age")
                && let Some(seconds) = argument.and_then(|seconds| seconds.parse().ok())
            {
                max_age = Some(Duration::from_secs(seconds));
            }
        }
    }
    max_age
}
