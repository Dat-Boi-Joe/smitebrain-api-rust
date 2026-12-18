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
}

impl<T> Response<T> {
    pub(crate) fn new(data: T, release: String, headers: &HeaderMap) -> Self {
        Self {
            data,
            release,
            etag: headers
                .get(ETAG)
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned),
            cache_lifetime: cache_lifetime(headers),
        }
    }

    /// The same response metadata around different data.
    pub(crate) fn with_data<U>(self, data: U) -> Response<U> {
        Response {
            data,
            release: self.release,
            etag: self.etag,
            cache_lifetime: self.cache_lifetime,
        }
    }
}

/// The freshness lifetime a `Cache-Control` header grants a private cache.
fn cache_lifetime(headers: &HeaderMap) -> Option<Duration> {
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
