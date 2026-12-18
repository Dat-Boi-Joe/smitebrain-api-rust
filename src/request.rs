use std::borrow::Cow;
use std::future::{Future, IntoFuture};
use std::pin::Pin;

use reqwest::StatusCode;
use reqwest::header::IF_NONE_MATCH;

use crate::{Client, Error, NotModified, Response, Revalidated, retry};

/// What a request resolves through: a boxed, sendable future.
type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// Turns a success response into the typed result for one endpoint.
pub(crate) type Decode<T> = fn(reqwest::Response) -> BoxFuture<Result<Response<T>, Error>>;

/// A request that has not been sent yet. Every endpoint method on
/// [`Client`] returns one.
///
/// Await it to send the request and get the [`Response`]. To revalidate data
/// you already hold, call [`if_none_match`](Self::if_none_match) first.
///
/// A request borrows nothing, so it can be moved into a spawned task; call
/// [`into_future`](IntoFuture::into_future) where a future is needed rather
/// than an `.await`.
///
/// ```no_run
/// # async fn run() -> Result<(), smitebrain_api::Error> {
/// use smitebrain_api::{Client, GodsOptions};
///
/// let client = Client::new();
/// let request = client.gods(GodsOptions::default());
/// // Nothing has been sent so far.
/// let gods = request.await?;
/// println!("{} gods", gods.data.len());
/// # Ok(())
/// # }
/// ```
#[derive(Debug)]
#[must_use = "a request does nothing until it is awaited"]
pub struct Request<T> {
    client: Client,
    path: Cow<'static, str>,
    query: Vec<(&'static str, String)>,
    decode: Decode<T>,
}

impl<T> Request<T> {
    pub(crate) fn new(
        client: &Client,
        path: impl Into<Cow<'static, str>>,
        query: Vec<(&'static str, String)>,
        decode: Decode<T>,
    ) -> Self {
        Self {
            client: client.clone(),
            path: path.into(),
            query,
            decode,
        }
    }

    /// Make the request conditional on the data having changed since
    /// `etag` was received.
    ///
    /// Pass the [`etag`](Response::etag) of a response you kept, verbatim
    /// (quotes included). It is sent as the `If-None-Match` header, and the
    /// request then resolves to a [`Revalidated`]: either
    /// [`Fresh`](Revalidated::Fresh) data with its new `ETag`, or
    /// [`NotModified`](Revalidated::NotModified) when what you hold is still
    /// current. Not modified is a normal outcome, not an [`Error`].
    ///
    /// Use the `ETag` with the same endpoint and the same parameters it came
    /// from: it identifies one exact response.
    ///
    /// ```no_run
    /// # async fn run() -> Result<(), smitebrain_api::Error> {
    /// use smitebrain_api::{Client, GodsOptions, Revalidated};
    ///
    /// let client = Client::new();
    /// let mut gods = client.gods(GodsOptions::default()).await?;
    ///
    /// // Later: ask again, but only download the catalogue if it changed.
    /// if let Some(etag) = gods.etag.clone() {
    ///     match client.gods(GodsOptions::default()).if_none_match(etag).await? {
    ///         Revalidated::Fresh(newer) => gods = newer,
    ///         Revalidated::NotModified(unchanged) => {
    ///             println!("still current for {:?}", unchanged.cache_lifetime);
    ///         }
    ///     }
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn if_none_match(self, etag: impl Into<String>) -> ConditionalRequest<T> {
        ConditionalRequest {
            request: self,
            etag: etag.into(),
        }
    }

    async fn send(&self, etag: Option<&str>) -> Result<reqwest::Response, Error> {
        let mut request = self.client.request(&self.path, &self.query);
        if let Some(etag) = etag {
            request = request.header(IF_NONE_MATCH, etag);
        }
        request.send().await.map_err(Error::Transport)
    }

    async fn decode(&self, response: reqwest::Response) -> Result<Response<T>, Error> {
        if !response.status().is_success() {
            return Err(Error::from_response(response).await);
        }
        (self.decode)(response).await
    }
}

impl<T: Send + 'static> IntoFuture for Request<T> {
    type Output = Result<Response<T>, Error>;
    type IntoFuture = BoxFuture<Self::Output>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(async move {
            retry::run(self.client.retry_policy(), || async {
                let response = self.send(None).await?;
                self.decode(response).await
            })
            .await
        })
    }
}

/// A [`Request`] that carries a prior `ETag`, made by
/// [`Request::if_none_match`].
///
/// Await it to send the request and get a [`Revalidated`].
///
/// ```no_run
/// # async fn run() -> Result<(), smitebrain_api::Error> {
/// use smitebrain_api::{Client, Revalidated};
///
/// let client = Client::new();
/// let manifest = client.manifest().await?;
/// let etag = manifest.etag.clone().unwrap_or_default();
///
/// let conditional = client.manifest().if_none_match(etag);
/// match conditional.await? {
///     Revalidated::Fresh(newer) => println!("new release {}", newer.release),
///     Revalidated::NotModified(_) => println!("still {}", manifest.release),
/// }
/// # Ok(())
/// # }
/// ```
#[derive(Debug)]
#[must_use = "a request does nothing until it is awaited"]
pub struct ConditionalRequest<T> {
    request: Request<T>,
    etag: String,
}

impl<T: Send + 'static> IntoFuture for ConditionalRequest<T> {
    type Output = Result<Revalidated<T>, Error>;
    type IntoFuture = BoxFuture<Self::Output>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(async move {
            retry::run(self.request.client.retry_policy(), || async {
                let response = self.request.send(Some(&self.etag)).await?;
                if response.status() == StatusCode::NOT_MODIFIED {
                    return Ok(Revalidated::NotModified(NotModified::new(
                        response.headers(),
                    )));
                }
                self.request.decode(response).await.map(Revalidated::Fresh)
            })
            .await
        })
    }
}
