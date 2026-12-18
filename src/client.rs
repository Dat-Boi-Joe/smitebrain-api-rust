use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::request::Decode;
use crate::stats::GodStatsMeta;
use crate::{
    Error, God, GodStatsList, GodStatsOptions, GodsOptions, Manifest, Rank, Request, Response,
};

/// The production API, used unless [`ClientBuilder::base_url`] overrides it.
pub const DEFAULT_BASE_URL: &str = "https://api.smitebrain.com";

/// An async client for the SmiteBrain API.
///
/// Each endpoint method returns a [`Request`]: await it for the
/// [`Response`], or add [`if_none_match`](Request::if_none_match) first to
/// revalidate data you already hold.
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
    /// (about once a minute is suggested) to notice a new release. Reading
    /// it with [`if_none_match`](Request::if_none_match) keeps that cheap.
    ///
    /// ```no_run
    /// # async fn run() -> Result<(), smitebrain_api::Error> {
    /// let response = smitebrain_api::Client::new().manifest().await?;
    /// println!("release {}, etag {:?}", response.release, response.etag);
    /// for window in &response.data.scopes.windows {
    ///     println!("{}", window.id);
    /// }
    ///
    /// // Later: has anything been released since?
    /// use smitebrain_api::Revalidated;
    ///
    /// let client = smitebrain_api::Client::new();
    /// let etag = response.etag.clone().unwrap_or_default();
    /// match client.manifest().if_none_match(etag).await? {
    ///     Revalidated::Fresh(newer) => println!("new release {}", newer.release),
    ///     Revalidated::NotModified(_) => println!("no new release"),
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn manifest(&self) -> Request<Manifest> {
        self.get("/v1", Vec::new())
    }

    /// Fetch the full god catalogue in one call.
    ///
    /// This is a large response (close to 1 MB) and counts toward the bulk
    /// limit of 30 requests per minute, so keep the result rather than
    /// fetching it repeatedly. To check a kept catalogue without downloading
    /// it again, add [`if_none_match`](Request::if_none_match) with its
    /// `ETag`.
    ///
    /// Set [`GodsOptions::release`] to pin the request to the release a
    /// manifest named, so that it belongs to the same data set as other
    /// requests pinned to it. Once the API moves to a newer release, a pinned
    /// request fails with HTTP status 410: read the manifest again.
    ///
    /// ```no_run
    /// # async fn run() -> Result<(), smitebrain_api::Error> {
    /// use smitebrain_api::GodsOptions;
    ///
    /// let client = smitebrain_api::Client::new();
    /// let gods = client.gods(GodsOptions::default()).await?;
    /// println!("release {}", gods.release);
    /// for god in &gods.data {
    ///     println!("{} {} {:?}", god.id, god.name, god.icon);
    /// }
    ///
    /// // The same catalogue, pinned to the release the manifest names.
    /// let manifest = client.manifest().await?;
    /// let pinned = GodsOptions::new().release(manifest.release);
    /// let gods = client.gods(pinned).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn gods(&self, options: GodsOptions) -> Request<Vec<God>> {
        let mut query = Vec::new();
        if let Some(release) = options.release {
            query.push(("release", release));
        }
        self.get("/v1/gods", query)
    }

    /// Fetch god stats for one ranked Conquest cohort: every god with games
    /// at `rank` and above, with its win rate, pick rate, roles and averages.
    ///
    /// The API requires `rank`. Everything in `options` is optional; what is
    /// left out is not sent, so the API's defaults apply: all roles, the
    /// current patch, sorted by games, every god.
    ///
    /// The API assigns no tier or grade. For a tier list it suggests sorting
    /// by [`GodStatsSort::WinRateLowerBound`](crate::GodStatsSort::WinRateLowerBound)
    /// with a minimum of 50 games.
    ///
    /// Set [`GodStatsOptions::release`] to pin the request to the release a
    /// manifest named. Once the API moves to a newer release, a pinned
    /// request fails with HTTP status 410: read the manifest again.
    ///
    /// To revalidate stats you kept, add
    /// [`if_none_match`](Request::if_none_match) with their `ETag`.
    ///
    /// ```no_run
    /// # async fn run() -> Result<(), smitebrain_api::Error> {
    /// use smitebrain_api::{GodStatsOptions, GodStatsSort, Rank, Role};
    ///
    /// let client = smitebrain_api::Client::new();
    ///
    /// // Every god at Master and above, with the API's defaults.
    /// let stats = client.god_stats(Rank::Master, GodStatsOptions::default()).await?;
    /// println!("{} gods from release {}", stats.data.gods.len(), stats.release);
    ///
    /// // A jungle tier list.
    /// let options = GodStatsOptions::new()
    ///     .role(Role::Jungle)
    ///     .sort(GodStatsSort::WinRateLowerBound)
    ///     .min_games(50);
    /// let tier_list = client.god_stats(Rank::Master, options).await?;
    /// for god in &tier_list.data.gods {
    ///     let name = tier_list.data.names.get(&god.god).map_or("?", String::as_str);
    ///     println!("{name}: {:?} over {} games", god.win_rate_lower_bound, god.games);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn god_stats(&self, rank: Rank, options: GodStatsOptions) -> Request<GodStatsList> {
        let mut query = vec![("rank", rank.as_str().to_owned())];
        if let Some(role) = &options.role {
            query.push(("role", role.as_str().to_owned()));
        }
        if let Some(window) = &options.window {
            query.push(("window", window.as_str().to_owned()));
        }
        if let Some(sort) = options.sort {
            query.push(("sort", sort.as_str().to_owned()));
        }
        if let Some(min_games) = options.min_games {
            query.push(("minGames", min_games.to_string()));
        }
        if let Some(limit) = options.limit {
            query.push(("limit", limit.to_string()));
        }
        if let Some(release) = options.release {
            query.push(("release", release));
        }
        let decode: Decode<GodStatsList> = |response| {
            Box::pin(async {
                let (gods, meta, response) = decode::<_, GodStatsMeta>(response).await?;
                Ok(response.with_data(meta.into_list(gods)))
            })
        };
        Request::new(self, "/v1/stats/gods", query, decode)
    }

    /// A request for an endpoint whose `meta` this crate reads only the
    /// release from.
    fn get<T: DeserializeOwned + Send + 'static>(
        &self,
        path: &'static str,
        query: Vec<(&'static str, String)>,
    ) -> Request<T> {
        let decode: Decode<T> = |response| {
            Box::pin(async {
                let (data, NoMeta {}, response) = decode(response).await?;
                Ok(response.with_data(data))
            })
        };
        Request::new(self, path, query, decode)
    }

    /// A GET for `path` with `query` percent-encoded onto it.
    pub(crate) fn request(&self, path: &str, query: &[(&str, String)]) -> reqwest::RequestBuilder {
        let url = format!("{}{}", self.base_url, path);
        match reqwest::Url::parse(&url) {
            Ok(mut url) => {
                if !query.is_empty() {
                    url.query_pairs_mut().extend_pairs(query);
                }
                self.http.get(url)
            }
            // Let reqwest report a base URL it cannot use.
            Err(_) => self.http.get(url),
        }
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

/// Read a success body: the endpoint's data, its own `meta` fields, and the
/// response metadata.
async fn decode<T: DeserializeOwned, M: DeserializeOwned>(
    response: reqwest::Response,
) -> Result<(T, M, Response<()>), Error> {
    let headers = response.headers().clone();
    let envelope: Envelope<T, M> = response.json().await.map_err(|err| {
        if err.is_decode() {
            Error::Decode(err)
        } else {
            Error::Transport(err)
        }
    })?;
    Ok((
        envelope.data,
        envelope.meta.rest,
        Response::new((), envelope.meta.release, &headers),
    ))
}

/// Every success body is wrapped as `{"data": ..., "meta": {...}}`.
#[derive(Deserialize)]
struct Envelope<T, M> {
    data: T,
    meta: Meta<M>,
}

/// `meta` always names the release; the rest depends on the endpoint.
#[derive(Deserialize)]
struct Meta<M> {
    release: String,
    #[serde(flatten)]
    rest: M,
}

/// For endpoints whose `meta` this crate reads nothing more from.
#[derive(Deserialize)]
struct NoMeta {}
