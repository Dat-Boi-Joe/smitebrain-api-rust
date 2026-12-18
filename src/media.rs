use std::future::{Future, IntoFuture};
use std::pin::Pin;
use std::time::Duration;

use reqwest::StatusCode;
use reqwest::header::{CONTENT_TYPE, IF_NONE_MATCH};

use crate::{Client, Error, NotModified, retry};

/// What a media request resolves through: a boxed, sendable future.
type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// A downloaded image: the raw bytes plus what a caller needs to use, cache
/// and revalidate them. [`Client::media`](crate::Client::media) returns one.
///
/// Images are not wrapped like the API's data: there is no release, so this
/// is not a [`Response`](crate::Response).
///
/// ```no_run
/// # async fn run() -> Result<(), smitebrain_api::Error> {
/// let client = smitebrain_api::Client::new();
/// let media = client
///     .media("https://api.smitebrain.com/v1/media/gods/icons/achilles.png")
///     .await?;
/// println!("{} bytes of {:?}", media.bytes.len(), media.content_type);
/// println!("etag {:?}, fresh for {:?}", media.etag, media.cache_lifetime);
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Media {
    /// The image, exactly as the server sent it.
    pub bytes: Vec<u8>,
    /// The response's `Content-Type` header, verbatim, such as
    /// `"image/png"`, or `None` if the server sent none.
    pub content_type: Option<String>,
    /// The response's `ETag` header, verbatim (quotes included), or `None`
    /// if the server sent none. Pass it to
    /// [`MediaRequest::if_none_match`] to revalidate the image later.
    pub etag: Option<String>,
    /// How long the image may be reused without asking again, from the
    /// `Cache-Control` header. The API lets images be cached for a day. It
    /// reads like [`Response::cache_lifetime`](crate::Response::cache_lifetime).
    pub cache_lifetime: Option<Duration>,
    /// The response's `RateLimit-Policy` header, verbatim, or `None` if the
    /// server sent none. It reads like
    /// [`Response::rate_limit_policy`](crate::Response::rate_limit_policy).
    pub rate_limit_policy: Option<String>,
}

/// A media download that has not been sent yet, made by
/// [`Client::media`](crate::Client::media).
///
/// Await it to send the request and get the [`Media`]. To revalidate an
/// image you already hold, call [`if_none_match`](Self::if_none_match)
/// first. It borrows nothing, so it can be moved into a spawned task.
///
/// ```no_run
/// # async fn run() -> Result<(), smitebrain_api::Error> {
/// let client = smitebrain_api::Client::new();
/// let request = client.media("https://api.smitebrain.com/v1/media/gods/icons/achilles.png");
/// // Nothing has been sent so far.
/// let media = request.await?;
/// println!("{} bytes", media.bytes.len());
/// # Ok(())
/// # }
/// ```
#[derive(Debug)]
#[must_use = "a request does nothing until it is awaited"]
pub struct MediaRequest {
    client: Client,
    url: String,
}

impl MediaRequest {
    pub(crate) fn new(client: &Client, url: &str) -> Self {
        Self {
            client: client.clone(),
            url: url.to_owned(),
        }
    }

    /// Send the download once, with `etag` as `If-None-Match` if given.
    async fn send(&self, etag: Option<&str>) -> Result<reqwest::Response, Error> {
        let mut request = self.client.http_get(self.url.as_str());
        if let Some(etag) = etag {
            request = request.header(IF_NONE_MATCH, etag);
        }
        request.send().await.map_err(Error::Transport)
    }

    /// Make the download conditional on the image having changed since
    /// `etag` was received.
    ///
    /// Pass the [`etag`](Media::etag) of an image you kept, verbatim (quotes
    /// included), with the same URL it came from. It is sent as the
    /// `If-None-Match` header, and the request then resolves to a
    /// [`MediaRevalidated`]: either the [`Fresh`](MediaRevalidated::Fresh)
    /// image with its new `ETag`, or
    /// [`NotModified`](MediaRevalidated::NotModified) when what you hold is
    /// still current. Not modified is a normal outcome, not an [`Error`].
    ///
    /// ```no_run
    /// # async fn run() -> Result<(), smitebrain_api::Error> {
    /// use smitebrain_api::{Client, MediaRevalidated};
    ///
    /// let client = Client::new();
    /// let url = "https://api.smitebrain.com/v1/media/gods/icons/achilles.png";
    /// let mut icon = client.media(url).await?;
    ///
    /// // A day later: ask again, but only download the image if it changed.
    /// if let Some(etag) = icon.etag.clone() {
    ///     match client.media(url).if_none_match(etag).await? {
    ///         MediaRevalidated::Fresh(newer) => icon = newer,
    ///         MediaRevalidated::NotModified(unchanged) => {
    ///             println!("still current for {:?}", unchanged.cache_lifetime);
    ///         }
    ///     }
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn if_none_match(self, etag: impl Into<String>) -> ConditionalMediaRequest {
        ConditionalMediaRequest {
            request: self,
            etag: etag.into(),
        }
    }
}

impl IntoFuture for MediaRequest {
    type Output = Result<Media, Error>;
    type IntoFuture = BoxFuture<Self::Output>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(async move {
            retry::run(self.client.retry_policy(), || async {
                read(self.send(None).await?).await
            })
            .await
        })
    }
}

/// A [`MediaRequest`] that carries a prior `ETag`, made by
/// [`MediaRequest::if_none_match`].
///
/// Await it to send the request and get a [`MediaRevalidated`].
///
/// ```no_run
/// # async fn run() -> Result<(), smitebrain_api::Error> {
/// use smitebrain_api::{Client, MediaRevalidated};
///
/// let client = Client::new();
/// let saved_etag = "\"3bdea5f0eae64e87867a420489e670e69fe9e29147341e6d944395862b86d1b2\"";
/// let conditional = client
///     .media("https://api.smitebrain.com/v1/media/gods/icons/achilles.png")
///     .if_none_match(saved_etag);
/// match conditional.await? {
///     MediaRevalidated::Fresh(icon) => println!("{} new bytes", icon.bytes.len()),
///     MediaRevalidated::NotModified(_) => println!("the image has not changed"),
/// }
/// # Ok(())
/// # }
/// ```
#[derive(Debug)]
#[must_use = "a request does nothing until it is awaited"]
pub struct ConditionalMediaRequest {
    request: MediaRequest,
    etag: String,
}

impl IntoFuture for ConditionalMediaRequest {
    type Output = Result<MediaRevalidated, Error>;
    type IntoFuture = BoxFuture<Self::Output>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(async move {
            retry::run(self.request.client.retry_policy(), || async {
                let response = self.request.send(Some(&self.etag)).await?;
                if response.status() == StatusCode::NOT_MODIFIED {
                    return Ok(MediaRevalidated::NotModified(NotModified::new(
                        response.headers(),
                    )));
                }
                read(response).await.map(MediaRevalidated::Fresh)
            })
            .await
        })
    }
}

/// The outcome of a conditional media download, one made with
/// [`MediaRequest::if_none_match`]. It is the image counterpart of
/// [`Revalidated`](crate::Revalidated).
///
/// ```no_run
/// # async fn run() -> Result<(), smitebrain_api::Error> {
/// use smitebrain_api::{Client, MediaRevalidated};
///
/// let client = Client::new();
/// let saved_etag = "\"3bdea5f0eae64e87867a420489e670e69fe9e29147341e6d944395862b86d1b2\"";
/// let outcome = client
///     .media("https://api.smitebrain.com/v1/media/gods/icons/achilles.png")
///     .if_none_match(saved_etag)
///     .await?;
/// match outcome {
///     MediaRevalidated::Fresh(icon) => println!("changed, etag {:?}", icon.etag),
///     MediaRevalidated::NotModified(_) => println!("nothing changed"),
/// }
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaRevalidated {
    /// The image changed, or the `ETag` did not match: here is the current
    /// image, with the `ETag` to send next time.
    Fresh(Media),
    /// The image the `ETag` came with is still current. The API sent no
    /// body.
    NotModified(NotModified),
}

/// Read a media response: the body of a success, an error for anything else.
async fn read(response: reqwest::Response) -> Result<Media, Error> {
    let status = response.status();
    if !status.is_success() {
        return Err(Error::from_response(response).await);
    }
    let content_type = response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    // The `ETag` and `Cache-Control` headers read the same on every
    // response, so take them the way a not-modified outcome does.
    let NotModified {
        etag,
        cache_lifetime,
        rate_limit_policy,
    } = NotModified::new(response.headers());
    let bytes = response.bytes().await.map_err(Error::Transport)?;
    Ok(Media {
        bytes: bytes.into(),
        content_type,
        etag,
        cache_lifetime,
        rate_limit_policy,
    })
}
