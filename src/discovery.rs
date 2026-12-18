//! Discovery data: the API home and the API catalogue.

use std::future::{Future, IntoFuture};
use std::pin::Pin;
use std::time::Duration;

use reqwest::StatusCode;
use reqwest::header::IF_NONE_MATCH;
use serde::{Deserialize, Serialize};

use crate::response::{cache_lifetime, etag, rate_limit_policy};
use crate::{Client, Error, NotModified, retry};

/// What an API catalogue request resolves through: a boxed, sendable future.
type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// Options for [`Client::home`](crate::Client::home).
///
/// Every field is optional. A field left as `None` is not sent, so the API's
/// own default applies.
///
/// ```
/// use smitebrain_api::HomeOptions;
///
/// let options = HomeOptions::new().release("r1797556484-e85ff0bde96f4bb4");
/// assert_eq!(options.release.as_deref(), Some("r1797556484-e85ff0bde96f4bb4"));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct HomeOptions {
    /// Pin the request to this release ID, as read from the manifest.
    /// Unpinned, the API answers from its current release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<String>,
}

impl HomeOptions {
    /// No options: the API's defaults apply.
    pub fn new() -> Self {
        Self::default()
    }

    /// Pin the request to this release ID, as read from the manifest.
    pub fn release(mut self, release: impl Into<String>) -> Self {
        self.release = Some(release.into());
        self
    }
}

/// The API home, as returned by `GET /`: what the API is and where its
/// documentation lives.
///
/// ```no_run
/// # async fn run() -> Result<(), smitebrain_api::Error> {
/// use smitebrain_api::{Client, HomeOptions};
///
/// let home = Client::new().home(HomeOptions::default()).await?.data;
/// println!("{} ({}): {}", home.name, home.stability, home.start);
/// println!("docs at {}", home.links.docs);
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ApiHome {
    /// The API's name, `"smitebrain API"` at the time of writing.
    pub name: String,
    /// API stability level, `"beta"` at the time of writing.
    pub stability: String,
    /// Where an agent should start reading.
    pub start: String,
    /// Where the API's documentation and endpoints live.
    pub links: HomeLinks,
}

/// The links the API home names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct HomeLinks {
    /// The manifest: the current release and the available scopes.
    pub manifest: String,
    /// The HTML API reference.
    pub docs: String,
    /// The Markdown quick start.
    pub quick_start: String,
    /// The OpenAPI JSON document.
    pub openapi: String,
    /// The plain-text guide for agents.
    pub llms: String,
    /// The MCP Streamable HTTP endpoint.
    pub mcp: String,
    /// The agent guide with REST and MCP examples.
    pub skill: String,
}

/// The API catalogue, as returned by `GET /.well-known/api-catalog`
/// ([RFC 9727](https://www.rfc-editor.org/info/rfc9727)): links to the
/// API's description and documentation, grouped by API.
///
/// ```no_run
/// # async fn run() -> Result<(), smitebrain_api::Error> {
/// let catalog = smitebrain_api::Client::new().api_catalog().await?.data;
/// for entry in &catalog.linkset {
///     for link in &entry.service_desc {
///         println!("{} is described at {}", entry.anchor, link.href);
///     }
/// }
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ApiCatalog {
    /// One entry per API the catalogue lists.
    pub linkset: Vec<ApiCatalogEntry>,
}

/// One API in an [`ApiCatalog`] and its links.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ApiCatalogEntry {
    /// The API's base URL.
    pub anchor: String,
    /// Machine-readable descriptions of the API, such as its OpenAPI
    /// document.
    #[serde(rename = "service-desc", default)]
    pub service_desc: Vec<ApiCatalogLink>,
    /// Human-readable documentation.
    #[serde(rename = "service-doc", default)]
    pub service_doc: Vec<ApiCatalogLink>,
    /// Other documents that describe the API, such as a plain-text guide.
    #[serde(default)]
    pub describedby: Vec<ApiCatalogLink>,
}

/// A link in an [`ApiCatalogEntry`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ApiCatalogLink {
    /// The document's URL.
    pub href: String,
    /// The document's media type, such as `"text/plain"`, if the API gave
    /// one.
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub media_type: Option<String>,
}

/// A fetched [`ApiCatalog`] with what a caller needs to cache and
/// revalidate it. [`Client::api_catalog`](crate::Client::api_catalog)
/// returns one.
///
/// The catalogue is not computed from a data release, so unlike a
/// [`Response`](crate::Response) it names none.
///
/// ```no_run
/// # async fn run() -> Result<(), smitebrain_api::Error> {
/// let response = smitebrain_api::Client::new().api_catalog().await?;
/// println!("etag {:?}, fresh for {:?}", response.etag, response.cache_lifetime);
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ApiCatalogResponse {
    /// The catalogue.
    pub data: ApiCatalog,
    /// The response's `ETag` header, verbatim (quotes included), or `None`
    /// if the server sent none. Pass it to
    /// [`ApiCatalogRequest::if_none_match`] to revalidate later.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub etag: Option<String>,
    /// How long the catalogue may be reused without asking again, from the
    /// `Cache-Control` header. It reads like
    /// [`Response::cache_lifetime`](crate::Response::cache_lifetime).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_lifetime: Option<Duration>,
    /// The response's `RateLimit-Policy` header, verbatim, or `None` if the
    /// server sent none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_limit_policy: Option<String>,
}

/// An API catalogue request that has not been sent yet, made by
/// [`Client::api_catalog`](crate::Client::api_catalog).
///
/// Await it to send the request and get the [`ApiCatalogResponse`]. To
/// revalidate a catalogue you already hold, call
/// [`if_none_match`](Self::if_none_match) first.
///
/// ```no_run
/// # async fn run() -> Result<(), smitebrain_api::Error> {
/// let client = smitebrain_api::Client::new();
/// let request = client.api_catalog();
/// // Nothing has been sent so far.
/// let catalog = request.await?;
/// println!("{} entries", catalog.data.linkset.len());
/// # Ok(())
/// # }
/// ```
#[derive(Debug)]
#[must_use = "a request does nothing until it is awaited"]
pub struct ApiCatalogRequest {
    client: Client,
}

impl ApiCatalogRequest {
    pub(crate) fn new(client: &Client) -> Self {
        Self {
            client: client.clone(),
        }
    }

    /// Make the request conditional on the catalogue having changed since
    /// `etag` was received.
    ///
    /// Pass the [`etag`](ApiCatalogResponse::etag) of a catalogue you kept,
    /// verbatim (quotes included). The request then resolves to an
    /// [`ApiCatalogRevalidated`]: either the
    /// [`Fresh`](ApiCatalogRevalidated::Fresh) catalogue or
    /// [`NotModified`](ApiCatalogRevalidated::NotModified). Not modified is
    /// a normal outcome, not an [`Error`].
    ///
    /// ```no_run
    /// # async fn run() -> Result<(), smitebrain_api::Error> {
    /// use smitebrain_api::{ApiCatalogRevalidated, Client};
    ///
    /// let client = Client::new();
    /// let mut catalog = client.api_catalog().await?;
    ///
    /// // Later: ask again, but only download the catalogue if it changed.
    /// if let Some(etag) = catalog.etag.clone() {
    ///     match client.api_catalog().if_none_match(etag).await? {
    ///         ApiCatalogRevalidated::Fresh(newer) => catalog = newer,
    ///         ApiCatalogRevalidated::NotModified(unchanged) => {
    ///             println!("still current for {:?}", unchanged.cache_lifetime);
    ///         }
    ///     }
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn if_none_match(self, etag: impl Into<String>) -> ConditionalApiCatalogRequest {
        ConditionalApiCatalogRequest {
            request: self,
            etag: etag.into(),
        }
    }

    async fn send(&self, etag: Option<&str>) -> Result<reqwest::Response, Error> {
        let mut request = self.client.request("/.well-known/api-catalog", &[]);
        if let Some(etag) = etag {
            request = request.header(IF_NONE_MATCH, etag);
        }
        request.send().await.map_err(Error::Transport)
    }
}

impl IntoFuture for ApiCatalogRequest {
    type Output = Result<ApiCatalogResponse, Error>;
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

/// An [`ApiCatalogRequest`] that carries a prior `ETag`, made by
/// [`ApiCatalogRequest::if_none_match`].
///
/// Await it to send the request and get an [`ApiCatalogRevalidated`].
///
/// ```no_run
/// # async fn run() -> Result<(), smitebrain_api::Error> {
/// use smitebrain_api::{ApiCatalogRevalidated, Client};
///
/// let saved_etag = "\"04c5e488f6203aa72eb2cdd470fb06be43f3e55f015ec42626871682005d9b8f\"";
/// match Client::new().api_catalog().if_none_match(saved_etag).await? {
///     ApiCatalogRevalidated::Fresh(catalog) => println!("{} entries", catalog.data.linkset.len()),
///     ApiCatalogRevalidated::NotModified(_) => println!("nothing changed"),
/// }
/// # Ok(())
/// # }
/// ```
#[derive(Debug)]
#[must_use = "a request does nothing until it is awaited"]
pub struct ConditionalApiCatalogRequest {
    request: ApiCatalogRequest,
    etag: String,
}

impl IntoFuture for ConditionalApiCatalogRequest {
    type Output = Result<ApiCatalogRevalidated, Error>;
    type IntoFuture = BoxFuture<Self::Output>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(async move {
            retry::run(self.request.client.retry_policy(), || async {
                let response = self.request.send(Some(&self.etag)).await?;
                if response.status() == StatusCode::NOT_MODIFIED {
                    return Ok(ApiCatalogRevalidated::NotModified(NotModified::new(
                        response.headers(),
                    )));
                }
                read(response).await.map(ApiCatalogRevalidated::Fresh)
            })
            .await
        })
    }
}

/// The outcome of a conditional API catalogue request, one made with
/// [`ApiCatalogRequest::if_none_match`]. It is the catalogue counterpart of
/// [`Revalidated`](crate::Revalidated).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ApiCatalogRevalidated {
    /// The catalogue changed, or the `ETag` did not match: here is the
    /// current one, with the `ETag` to send next time.
    Fresh(ApiCatalogResponse),
    /// The catalogue the `ETag` came with is still current. The API sent no
    /// body.
    NotModified(NotModified),
}

/// Read a catalogue response: the body of a success, an error otherwise.
async fn read(response: reqwest::Response) -> Result<ApiCatalogResponse, Error> {
    if !response.status().is_success() {
        return Err(Error::from_response(response).await);
    }
    let headers = response.headers().clone();
    let data: ApiCatalog = response.json().await.map_err(|err| {
        if err.is_decode() {
            Error::Decode(err)
        } else {
            Error::Transport(err)
        }
    })?;
    Ok(ApiCatalogResponse {
        data,
        etag: etag(&headers),
        cache_lifetime: cache_lifetime(&headers),
        rate_limit_policy: rate_limit_policy(&headers),
    })
}
