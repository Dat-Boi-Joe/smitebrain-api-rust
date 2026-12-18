use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::{Error, God, Manifest, Response};

/// The production API, used unless [`ClientBuilder::base_url`] overrides it.
pub const DEFAULT_BASE_URL: &str = "https://api.smitebrain.com";

/// An async client for the SmiteBrain API.
///
/// Cloning is cheap: clones share one connection pool.
#[derive(Debug, Clone)]
pub struct Client {
    http: reqwest::Client,
    base_url: String,
}

impl Client {
    /// A client for the production API. No credentials are needed.
    pub fn new() -> Self {
        Self::builder().build()
    }

    /// Start configuring a client.
    pub fn builder() -> ClientBuilder {
        ClientBuilder::default()
    }

    /// Fetch the API manifest: the current release, the available time
    /// windows, the bulk download URLs and the licence terms.
    ///
    /// The API serves the manifest `no-cache`, so its
    /// [`cache_lifetime`](Response::cache_lifetime) is zero: read it again
    /// (about once a minute is suggested) to notice a new release.
    ///
    /// ```no_run
    /// # async fn run() -> Result<(), smitebrain_api::Error> {
    /// let response = smitebrain_api::Client::new().manifest().await?;
    /// println!("release {}, etag {:?}", response.release, response.etag);
    /// for window in &response.data.scopes.windows {
    ///     println!("{}", window.id);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub async fn manifest(&self) -> Result<Response<Manifest>, Error> {
        self.get("/v1").await
    }

    /// Fetch the full god catalogue in one call.
    ///
    /// This is a large response (close to 1 MB) and counts toward the bulk
    /// limit of 30 requests per minute, so keep the result rather than
    /// fetching it repeatedly.
    ///
    /// ```no_run
    /// # async fn run() -> Result<(), smitebrain_api::Error> {
    /// let gods = smitebrain_api::Client::new().gods().await?;
    /// println!("release {}", gods.release);
    /// for god in &gods.data {
    ///     println!("{} {} {:?}", god.id, god.name, god.icon);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub async fn gods(&self) -> Result<Response<Vec<God>>, Error> {
        self.get("/v1/gods").await
    }

    async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<Response<T>, Error> {
        let url = format!("{}{}", self.base_url, path);
        let response = self.http.get(url).send().await.map_err(Error::Transport)?;
        let status = response.status();
        if !status.is_success() {
            return Err(Error::Status {
                status: status.as_u16(),
            });
        }
        let headers = response.headers().clone();
        let envelope: Envelope<T> = response.json().await.map_err(|err| {
            if err.is_decode() {
                Error::Decode(err)
            } else {
                Error::Transport(err)
            }
        })?;
        Ok(Response::new(
            envelope.data,
            envelope.meta.release,
            &headers,
        ))
    }
}

impl Default for Client {
    fn default() -> Self {
        Self::new()
    }
}

/// Configures and builds a [`Client`].
#[derive(Debug, Clone, Default)]
pub struct ClientBuilder {
    base_url: Option<String>,
}

impl ClientBuilder {
    /// Send requests to a different server, such as a local mock in tests.
    /// A trailing slash is ignored.
    pub fn base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = Some(base_url.into());
        self
    }

    /// Build the client.
    pub fn build(self) -> Client {
        let base_url = self.base_url.unwrap_or_else(|| DEFAULT_BASE_URL.to_owned());
        Client {
            http: reqwest::Client::new(),
            base_url: base_url.trim_end_matches('/').to_owned(),
        }
    }
}

/// Every success body is wrapped as `{"data": ..., "meta": {...}}`.
#[derive(Deserialize)]
struct Envelope<T> {
    data: T,
    meta: Meta,
}

/// The part of `meta` every endpoint sends.
#[derive(Deserialize)]
struct Meta {
    release: String,
}
