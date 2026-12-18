use std::borrow::Cow;

use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::aspect_stats::AspectStatsMeta;
use crate::counter_picks::CounterPickMeta;
use crate::god_details::{GodDetailsListMeta, GodStatsDetailMeta};
use crate::god_matchups::{GodMatchupsData, GodMatchupsMeta};
use crate::god_ranks::{GodRankStatsData, GodRankStatsMeta};
use crate::item::{ItemMeta, path_segment};
use crate::item_stats::{ItemStatsDetailMeta, ItemStatsMeta};
use crate::recent_builds::BuildsMeta;
use crate::request::Decode;
use crate::retry::RetryPolicy;
use crate::search::SearchMeta;
use crate::stats::GodStatsMeta;
use crate::trends::{PatchTrendsMeta, RankTrendsMeta};
use crate::{
    ApiHome, AspectStatsList, AspectStatsOptions, BulkGodDetailsOptions, BulkRecentBuildsOptions,
    CounterPickList, CounterPickOptions, Error, God, GodDetailsList, GodMatchups,
    GodMatchupsOptions, GodOptions, GodRankStats, GodRankStatsOptions, GodRecentBuilds,
    GodRecentBuildsOptions, GodStatsDetail, GodStatsDetailOptions, GodStatsList, GodStatsOptions,
    FeedbackReceipt, FeedbackReport, GodsOptions, HomeOptions, Item, ItemDetail, ItemOptions, ItemStatsDetail, ItemStatsDetailOptions,
    ItemStatsList, ItemStatsOptions, ItemsOptions, LadderRank, Manifest, NameEntry, NamesOptions,
    Opponents, Patch, PatchTrends, PatchTrendsOptions, PatchesOptions, Rank, RankTrends,
    RankTrendsOptions, RanksOptions, RecentBuildsList, Request, Response, Role, SearchOptions,
    SearchResults, SearchType,
};

/// The production API, used unless [`ClientBuilder::base_url`] overrides it.
pub const DEFAULT_BASE_URL: &str = "https://api.smitebrain.com";

/// The `User-Agent` sent with every request: this crate's name, its version
/// and its repository, so the API operators can identify the client.
/// [`ClientBuilder::user_agent_suffix`] appends an application's own name.
pub const DEFAULT_USER_AGENT: &str = concat!(
    env!("CARGO_PKG_NAME"),
    "/",
    env!("CARGO_PKG_VERSION"),
    " (+",
    env!("CARGO_PKG_REPOSITORY"),
    ")"
);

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
    user_agent: String,
    retry: Option<RetryPolicy>,
}

impl Client {
    /// A client for the production API. No credentials are needed.
    ///
    /// Requests identify themselves with [`DEFAULT_USER_AGENT`].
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

    /// Fetch the API home: the API's name and stability level, where to
    /// start reading, and the links to its documentation and endpoints.
    ///
    /// The manifest is the better place to learn the current release; the
    /// home is for finding documentation. Set [`HomeOptions::release`] to pin
    /// the request to a release the manifest named.
    ///
    /// ```no_run
    /// # async fn run() -> Result<(), smitebrain_api::Error> {
    /// use smitebrain_api::HomeOptions;
    ///
    /// let client = smitebrain_api::Client::new();
    /// let home = client.home(HomeOptions::default()).await?;
    /// println!("{} is {}, release {}", home.data.name, home.data.stability, home.release);
    /// println!("OpenAPI document: {}", home.data.links.openapi);
    /// # Ok(())
    /// # }
    /// ```
    pub fn home(&self, options: HomeOptions) -> Request<ApiHome> {
        let mut query = Vec::new();
        if let Some(release) = options.release {
            query.push(("release", release));
        }
        self.get("/", query)
    }

    /// Fetch the API catalogue ([RFC 9727](https://www.rfc-editor.org/info/rfc9727)):
    /// links to the API's description and documentation.
    ///
    /// The catalogue is not tied to a data release, so it cannot be pinned
    /// and the result names no release. Add
    /// [`if_none_match`](crate::ApiCatalogRequest::if_none_match) to
    /// revalidate one you hold.
    ///
    /// ```no_run
    /// # async fn run() -> Result<(), smitebrain_api::Error> {
    /// let catalog = smitebrain_api::Client::new().api_catalog().await?;
    /// for entry in &catalog.data.linkset {
    ///     println!("{}: {} description links", entry.anchor, entry.service_desc.len());
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn api_catalog(&self) -> crate::ApiCatalogRequest {
        crate::ApiCatalogRequest::new(self)
    }

    /// Send a problem report to the API operators.
    ///
    /// The report is checked against the API's limits first; one that
    /// breaks them fails with [`Error::InvalidFeedback`] and nothing is
    /// sent. A report the API refuses (HTTP 400) or rate limits (429)
    /// fails with [`Error::Api`], like any other call.
    ///
    /// Unlike every other call, a report is **never retried**, even when a
    /// [`RetryPolicy`] is set: sending it again could file it twice. Retry
    /// it yourself if you want to.
    ///
    /// Do not put credentials or personal information in a report.
    ///
    /// ```no_run
    /// # async fn run() -> Result<(), smitebrain_api::Error> {
    /// use smitebrain_api::{Client, FeedbackCategory, FeedbackReport};
    ///
    /// let report = FeedbackReport::new(FeedbackCategory::WrongData, "Win rate looks too high")
    ///     .route("/v1/stats/gods");
    /// let receipt = Client::new().feedback(report).await?;
    /// println!("accepted: {}", receipt.accepted);
    /// # Ok(())
    /// # }
    /// ```
    pub async fn feedback(&self, report: FeedbackReport) -> Result<FeedbackReceipt, Error> {
        report.validate().map_err(Error::InvalidFeedback)?;
        let url = format!("{}/v1/feedback", self.base_url);
        let response = self
            .http
            .post(url)
            .header(reqwest::header::USER_AGENT, self.user_agent.as_str())
            .json(&report)
            .send()
            .await
            .map_err(Error::Transport)?;
        if !response.status().is_success() {
            return Err(Error::from_response(response).await);
        }
        let rate_limit_policy = crate::response::rate_limit_policy(response.headers());
        let body: crate::feedback::ReceiptBody = response.json().await.map_err(|err| {
            if err.is_decode() {
                Error::Decode(err)
            } else {
                Error::Transport(err)
            }
        })?;
        Ok(FeedbackReceipt {
            accepted: body.accepted,
            rate_limit_policy,
        })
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

    /// Download an image by its URL, such as a god's
    /// [`icon`](crate::God::icon).
    ///
    /// Pass a URL exactly as an API response gave it. It is requested as it
    /// is: the base URL is not involved, and no path is built or rewritten.
    /// The API asks clients to follow these URLs rather than construct
    /// `/v1/media` paths. The URL must be absolute; anything else fails
    /// with [`Error::Transport`] when the request is awaited.
    ///
    /// The result is the raw bytes with their content type, `ETag` and cache
    /// lifetime. The API lets images be cached for a day, so keep what you
    /// download; this crate caches nothing. To check a kept image without
    /// downloading it again, add
    /// [`if_none_match`](crate::MediaRequest::if_none_match) with its `ETag`.
    ///
    /// An image that does not exist fails with [`Error::Api`](crate::Error::Api) and status
    /// 404.
    ///
    /// ```no_run
    /// # async fn run() -> Result<(), smitebrain_api::Error> {
    /// use smitebrain_api::{Client, GodsOptions, MediaRevalidated};
    ///
    /// let client = Client::new();
    /// let gods = client.gods(GodsOptions::default()).await?;
    /// let Some(url) = gods.data.iter().find_map(|god| god.icon.as_deref()) else {
    ///     return Ok(());
    /// };
    ///
    /// let icon = client.media(url).await?;
    /// println!("{} bytes of {:?}", icon.bytes.len(), icon.content_type);
    ///
    /// // A day later: download it again only if it changed.
    /// if let Some(etag) = icon.etag.clone() {
    ///     match client.media(url).if_none_match(etag).await? {
    ///         MediaRevalidated::Fresh(newer) => println!("{} new bytes", newer.bytes.len()),
    ///         MediaRevalidated::NotModified(_) => println!("unchanged"),
    ///     }
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn media(&self, url: impl AsRef<str>) -> crate::MediaRequest {
        crate::MediaRequest::new(self, url.as_ref())
    }

    /// Fetch the full item catalogue in one call: every shop item, starter,
    /// relic, curio, consumable, god-specific item and aspect, plus the
    /// reserved identity of items removed from the game.
    ///
    /// This is a large response (about 300 kB) and counts toward the bulk
    /// limit of 30 requests per minute, so keep the result rather than
    /// fetching it repeatedly. To check a kept catalogue without downloading
    /// it again, add [`if_none_match`](Request::if_none_match) with its
    /// `ETag`. For one item, use [`item`](Self::item).
    ///
    /// Set [`ItemsOptions::release`] to pin the request to the release a
    /// manifest named, so that it belongs to the same data set as other
    /// requests pinned to it. Once the API moves to a newer release, a pinned
    /// request fails with HTTP status 410: read the manifest again.
    ///
    /// ```no_run
    /// # async fn run() -> Result<(), smitebrain_api::Error> {
    /// use smitebrain_api::{ItemStatus, ItemsOptions};
    ///
    /// let client = smitebrain_api::Client::new();
    /// let items = client.items(ItemsOptions::default()).await?;
    /// println!("release {}", items.release);
    /// for item in &items.data {
    ///     if item.status == ItemStatus::Active {
    ///         println!("{} {} {:?} {:?}", item.id, item.name, item.item_type, item.icon);
    ///     }
    /// }
    ///
    /// // The same catalogue, pinned to the release the manifest names.
    /// let manifest = client.manifest().await?;
    /// let pinned = ItemsOptions::new().release(manifest.release);
    /// let items = client.items(pinned).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn items(&self, options: ItemsOptions) -> Request<Vec<Item>> {
        let mut query = Vec::new();
        if let Some(release) = options.release {
            query.push(("release", release));
        }
        self.get("/v1/items", query)
    }

    /// Fetch one item: its cost, stats, direct recipe steps and icon, with
    /// the display names of the items its recipe refers to.
    ///
    /// `item` identifies the item the way the API allows: an item ID
    /// (`"item_11"`) or aspect ID (`"aspect_14"`), a current or reserved
    /// slug (`"bloodforge"`), the exact display name (`"Bloodforge"`), or a
    /// whole-word part of a name that matches only one item. Matching
    /// ignores case. It is sent as one percent-encoded path segment, so
    /// pass names as they are written, spaces and apostrophes included. IDs
    /// are the stable choice: they survive renames.
    ///
    /// When a partial name was matched, [`ItemDetail::requested`] says what
    /// it resolved to. An identifier that matches no item fails with HTTP
    /// status 404.
    ///
    /// Set [`ItemOptions::release`] to pin the request to the release a
    /// manifest named. Once the API moves to a newer release, a pinned
    /// request fails with HTTP status 410: read the manifest again.
    ///
    /// To revalidate an item you kept, add
    /// [`if_none_match`](Request::if_none_match) with its `ETag`.
    ///
    /// ```no_run
    /// # async fn run() -> Result<(), smitebrain_api::Error> {
    /// use smitebrain_api::ItemOptions;
    ///
    /// let client = smitebrain_api::Client::new();
    /// let response = client.item("item_2", ItemOptions::default()).await?;
    /// let item = &response.data.item;
    /// println!("{} costs {:?} gold, icon {:?}", item.name, item.cost, item.icon);
    /// for stat in &item.stats {
    ///     println!("  {} {} ({:?})", stat.value, stat.label, stat.unit);
    /// }
    /// for id in &item.builds_from {
    ///     let name = response.data.names.get(id).map_or("?", String::as_str);
    ///     println!("  built from {name}");
    /// }
    ///
    /// // By display name, pinned to the release the manifest names.
    /// let manifest = client.manifest().await?;
    /// let pinned = ItemOptions::new().release(manifest.release);
    /// let bloodforge = client.item("Bloodforge", pinned).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn item(&self, item: &str, options: ItemOptions) -> Request<ItemDetail> {
        let mut query = Vec::new();
        if let Some(release) = options.release {
            query.push(("release", release));
        }
        let decode: Decode<ItemDetail> = |response| {
            Box::pin(async {
                let (item, meta, response) = decode::<Item, ItemMeta>(response).await?;
                Ok(response.with_data(meta.into_detail(item)))
            })
        };
        let path = format!("/v1/items/{}", path_segment(item));
        Request::new(self, path, query, decode)
    }

    /// Fetch one god's detailed stats for a ranked Conquest cohort: its
    /// totals, role breakdown and averages, plus its results by aspect, by
    /// item (starters, relics, curios and core items) and against enemy
    /// gods.
    ///
    /// `god` is a god ID such as `"god_87"`, a slug such as `"thor"`, a name
    /// such as `"Hua Mulan"`, or a part of a name that matches one god only.
    /// It is percent-encoded into the path for you. The ID of the god that
    /// answered is in [`GodDetail::totals`](crate::GodDetail::totals).
    ///
    /// The API requires `rank`. Everything in `options` is optional; what is
    /// left out is not sent, so the API's defaults apply: all roles, the
    /// current patch, the 10 most played rows of each list, and only
    /// finished (tier 3) core items. The embedded matchups are the most
    /// played enemies, not the best or worst ones. A god without games in
    /// scope comes back with zero counts and `None` rates, not as an error.
    ///
    /// Set [`GodStatsDetailOptions::release`](crate::GodStatsDetailOptions::release)
    /// to pin the request to the release a manifest named. Once the API
    /// moves to a newer release, a pinned request fails with HTTP status
    /// 410: read the manifest again.
    ///
    /// To revalidate stats you kept, add
    /// [`if_none_match`](Request::if_none_match) with their `ETag`.
    ///
    /// ```no_run
    /// # async fn run() -> Result<(), smitebrain_api::Error> {
    /// use smitebrain_api::{GodStatsDetailOptions, Rank, RoleFilter, StatsWindow};
    ///
    /// let client = smitebrain_api::Client::new();
    ///
    /// // Thor at Master and above, with the API's defaults.
    /// let thor = client
    ///     .god_stats_detail("Thor", Rank::Master, GodStatsDetailOptions::default())
    ///     .await?;
    /// let name = |id: &str| thor.data.names.get(id).map_or("?", String::as_str).to_owned();
    /// let god = &thor.data.god;
    /// println!("{}: {:?} over {} games", name(&god.totals.god), god.totals.win_rate, god.totals.games);
    /// for item in &god.core {
    ///     println!("{}: used in {:?} of games", name(&item.item), item.use_rate);
    /// }
    /// for matchup in &god.matchups {
    ///     println!("against {}: {:?}", name(&matchup.opponent), matchup.delta);
    /// }
    ///
    /// // The same god in its main role over 30 days, with longer lists.
    /// let options = GodStatsDetailOptions::new()
    ///     .role(RoleFilter::Main)
    ///     .window(StatsWindow::Days30)
    ///     .limit(50);
    /// let thor = client.god_stats_detail("god_87", Rank::Master, options).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn god_stats_detail(
        &self,
        god: impl AsRef<str>,
        rank: Rank,
        options: GodStatsDetailOptions,
    ) -> Request<GodStatsDetail> {
        let mut query = vec![("rank", rank.as_str().to_owned())];
        if let Some(role) = &options.role {
            query.push(("role", role.as_str().to_owned()));
        }
        if let Some(window) = &options.window {
            query.push(("window", window.as_str().to_owned()));
        }
        if let Some(min_games) = options.min_games {
            query.push(("minGames", min_games.to_string()));
        }
        if let Some(limit) = options.limit {
            query.push(("limit", limit.to_string()));
        }
        if let Some(include_components) = options.include_components {
            query.push(("includeComponents", include_components.to_string()));
        }
        if let Some(release) = options.release {
            query.push(("release", release));
        }
        let decode: Decode<GodStatsDetail> = |response| {
            Box::pin(async {
                let (god, meta, response) = decode::<_, GodStatsDetailMeta>(response).await?;
                Ok(response.with_data(meta.into_detail(god)))
            })
        };
        let path = format!("/v1/stats/gods/{}", path_segment(god.as_ref()));
        Request::new(self, path, query, decode)
    }

    /// Fetch the detailed stats of every god in one call: what
    /// [`god_stats_detail`](Self::god_stats_detail) returns for one god, for
    /// each god with games in the cohort.
    ///
    /// This is a large response (several megabytes) and counts toward the
    /// bulk limit of 30 requests per minute, which it shares with the other
    /// bulk endpoints. Keep the result rather than fetching it repeatedly;
    /// to check a kept one without downloading it again, add
    /// [`if_none_match`](Request::if_none_match) with its `ETag`.
    ///
    /// The API requires `rank`. Everything in `options` is optional; what is
    /// left out is not sent, so the API's defaults apply: all roles, the
    /// current patch, and every row of every list. Unlike the single-god
    /// endpoint, the core item lists keep items of every tier.
    ///
    /// The manifest lists a URL for this endpoint per rank and role, under
    /// [`BulkUrls::god_details`](crate::BulkUrls::god_details). This method
    /// makes the same request when given that rank and role, the manifest's
    /// current patch as the window, and the manifest's release as the pin.
    /// Once the API moves to a newer release, a pinned request fails with
    /// HTTP status 410: read the manifest again.
    ///
    /// ```no_run
    /// # async fn run() -> Result<(), smitebrain_api::Error> {
    /// use smitebrain_api::{BulkGodDetailsOptions, Rank, Role, StatsWindow};
    ///
    /// let client = smitebrain_api::Client::new();
    ///
    /// // Every god at Master and above, with the API's defaults.
    /// let details = client
    ///     .bulk_god_details(Rank::Master, BulkGodDetailsOptions::default())
    ///     .await?;
    /// for god in &details.data.gods {
    ///     let name = details.data.names.get(&god.totals.god).map_or("?", String::as_str);
    ///     println!("{name}: {} core items, {} matchups", god.core.len(), god.matchups.len());
    /// }
    ///
    /// // Junglers only, as one data set with the manifest it is pinned to.
    /// let manifest = client.manifest().await?;
    /// let options = BulkGodDetailsOptions::new()
    ///     .role(Role::Jungle)
    ///     .window(StatsWindow::Patch(manifest.data.current_patch.clone()))
    ///     .release(manifest.release);
    /// let junglers = client.bulk_god_details(Rank::Master, options).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn bulk_god_details(
        &self,
        rank: Rank,
        options: BulkGodDetailsOptions,
    ) -> Request<GodDetailsList> {
        let mut query = vec![("rank", rank.as_str().to_owned())];
        if let Some(role) = &options.role {
            query.push(("role", role.as_str().to_owned()));
        }
        if let Some(window) = &options.window {
            query.push(("window", window.as_str().to_owned()));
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
        let decode: Decode<GodDetailsList> = |response| {
            Box::pin(async {
                let (gods, meta, response) = decode::<_, GodDetailsListMeta>(response).await?;
                Ok(response.with_data(meta.into_list(gods)))
            })
        };
        Request::new(self, "/v1/stats/god-details", query, decode)
    }

    /// Fetch one god's full profile: identity, kit, abilities (with icon
    /// URLs and descriptions), base stats, aspects and skins.
    ///
    /// `god` identifies the god. Prefer its ID (`"god_87"`), which never
    /// changes; a slug (`"thor"`, current or reserved) and the display name
    /// (`"Thor"`, `"Hua Mulan"`) work too, as does a partial name when it
    /// matches whole words of exactly one god. Matching ignores case. The
    /// identifier is percent-encoded for you, and it must not be empty.
    ///
    /// The result is the same [`God`] that [`gods`](Self::gods) lists, so
    /// when you need many gods, fetch the catalogue once instead. An
    /// identifier that matches no god fails with HTTP status 404.
    ///
    /// Set [`GodOptions::release`] to pin the request to the release a
    /// manifest named. Once the API moves to a newer release, a pinned
    /// request fails with HTTP status 410: read the manifest again.
    ///
    /// To revalidate a god you kept, add
    /// [`if_none_match`](Request::if_none_match) with its `ETag`.
    ///
    /// ```no_run
    /// # async fn run() -> Result<(), smitebrain_api::Error> {
    /// use smitebrain_api::GodOptions;
    ///
    /// let client = smitebrain_api::Client::new();
    /// let thor = client.god("god_87", GodOptions::default()).await?.data;
    /// println!("{}, {:?}", thor.name, thor.title);
    /// for ability in &thor.abilities {
    ///     println!("{} {} {:?}", ability.slot, ability.name, ability.icon);
    /// }
    /// for stat in &thor.base_stats {
    ///     println!("{}: {:?}", stat.stat.as_str(), stat.points);
    /// }
    /// for aspect in &thor.aspects {
    ///     println!("{}: {:?}", aspect.name, aspect.description);
    /// }
    /// for skin in &thor.skins {
    ///     println!("{} {:?}", skin.name, skin.image);
    /// }
    ///
    /// // By name, pinned to the release the manifest names.
    /// let manifest = client.manifest().await?;
    /// let options = GodOptions::new().release(manifest.release);
    /// let mulan = client.god("Hua Mulan", options).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn god(&self, god: impl AsRef<str>, options: GodOptions) -> Request<God> {
        let path = format!("/v1/gods/{}", path_segment(god.as_ref()));
        let mut query = Vec::new();
        if let Some(release) = options.release {
            query.push(("release", release));
        }
        self.get(path, query)
    }

    /// Fetch one god's results by rank: its win rate in each exclusive SR
    /// band, and at each rank floor.
    ///
    /// [`GodRankStats::bands`] splits the god's games into SR ranges that do
    /// not overlap (Obsidian only, Master only, Demigod and above), which
    /// shows how the god performs as play gets better.
    /// [`GodRankStats::band_delta`] is the top band's win rate minus the
    /// bottom band's. [`GodRankStats::floors`] gives the god's record at
    /// each rank floor the other stats endpoints filter by.
    ///
    /// `god` is a god ID such as `"god_87"`, a slug such as `"thor"`, a name
    /// such as `"Hua Mulan"`, or a part of a name that matches one god only.
    /// It is percent-encoded into the path for you. An identifier that
    /// matches no god fails with HTTP status 404.
    ///
    /// This endpoint takes no rank, because it answers for all of them.
    /// Everything in `options` is optional; what is left out is not sent, so
    /// the API's defaults apply: all roles and the current patch. One patch
    /// can hold few games per band, so consider
    /// [`StatsWindow::Days30`](crate::StatsWindow::Days30).
    ///
    /// Set [`GodRankStatsOptions::release`] to pin the request to the
    /// release a manifest named. Once the API moves to a newer release, a
    /// pinned request fails with HTTP status 410: read the manifest again.
    ///
    /// To revalidate stats you kept, add
    /// [`if_none_match`](Request::if_none_match) with their `ETag`.
    ///
    /// ```no_run
    /// # async fn run() -> Result<(), smitebrain_api::Error> {
    /// use smitebrain_api::{GodRankStatsOptions, RoleFilter, StatsWindow};
    ///
    /// let client = smitebrain_api::Client::new();
    ///
    /// // Thor in every role over the current patch.
    /// let thor = client
    ///     .god_rank_stats("Thor", GodRankStatsOptions::default())
    ///     .await?
    ///     .data;
    /// for band in &thor.bands {
    ///     println!(
    ///         "{} ({} SR and up): {:?} over {} games",
    ///         band.band.as_str(),
    ///         band.min_sr,
    ///         band.win_rate,
    ///         band.games
    ///     );
    /// }
    /// println!("top band minus bottom band: {:?}", thor.band_delta);
    ///
    /// // The same god in its main role over 30 days.
    /// let options = GodRankStatsOptions::new()
    ///     .role(RoleFilter::Main)
    ///     .window(StatsWindow::Days30);
    /// let thor = client.god_rank_stats("god_87", options).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn god_rank_stats(
        &self,
        god: impl AsRef<str>,
        options: GodRankStatsOptions,
    ) -> Request<GodRankStats> {
        let mut query = Vec::new();
        if let Some(role) = &options.role {
            query.push(("role", role.as_str().to_owned()));
        }
        if let Some(window) = &options.window {
            query.push(("window", window.as_str().to_owned()));
        }
        if let Some(release) = options.release {
            query.push(("release", release));
        }
        let decode: Decode<GodRankStats> = |response| {
            Box::pin(async {
                let (data, meta, response) =
                    decode::<GodRankStatsData, GodRankStatsMeta>(response).await?;
                Ok(response.with_data(meta.into_stats(data)))
            })
        };
        let path = format!("/v1/stats/gods/{}/ranks", path_segment(god.as_ref()));
        Request::new(self, path, query, decode)
    }

    /// Fetch one god's matchups: its results against enemy gods, measured
    /// against its own win rate in the same scope. Use it for a god's best
    /// and worst matchups, or for "who do I ban when I play this god?".
    ///
    /// [`GodMatchups::baseline`] is the god's own record and each row's
    /// `delta` is that matchup's win rate minus the baseline's. An enemy
    /// counts whatever its own rank or role.
    ///
    /// `god` is a god ID such as `"god_87"`, a slug such as `"thor"`, a name
    /// such as `"Hua Mulan"`, or a part of a name that matches one god only.
    /// It is percent-encoded into the path for you. An identifier that
    /// matches no god fails with HTTP status 404.
    ///
    /// The API requires `rank`. Everything in `options` is optional; what is
    /// left out is not sent, so the API's defaults apply: all roles, the
    /// last 30 days (not the current patch), pairs with at least 30 games,
    /// and the 5 worst matchups. Pick the order with
    /// [`MatchupOrder`](crate::MatchupOrder): worst first, best first or
    /// most played first. Worst and best also drop the rows on the other
    /// side of the baseline.
    ///
    /// [`GodMatchupsOptions::opponent`] asks for one pair even when it has
    /// fewer games than the minimum, so check its game count before quoting
    /// its win rate.
    ///
    /// Set [`GodMatchupsOptions::release`] to pin the request to the release
    /// a manifest named. Once the API moves to a newer release, a pinned
    /// request fails with HTTP status 410: read the manifest again.
    ///
    /// To revalidate matchups you kept, add
    /// [`if_none_match`](Request::if_none_match) with their `ETag`.
    ///
    /// ```no_run
    /// # async fn run() -> Result<(), smitebrain_api::Error> {
    /// use smitebrain_api::{GodMatchupsOptions, MatchupOrder, Rank, Role};
    ///
    /// let client = smitebrain_api::Client::new();
    ///
    /// // Thor's five worst matchups at Master and above.
    /// let worst = client
    ///     .god_matchups("Thor", Rank::Master, GodMatchupsOptions::default())
    ///     .await?
    ///     .data;
    /// println!("usually wins {:?}", worst.baseline.win_rate);
    /// for matchup in &worst.matchups {
    ///     let name = worst.names.get(&matchup.opponent).map_or("?", String::as_str);
    ///     println!("against {name}: {:?} ({:?})", matchup.win_rate, matchup.delta);
    /// }
    ///
    /// // Its ten best matchups against junglers with at least 100 games.
    /// let options = GodMatchupsOptions::new()
    ///     .order(MatchupOrder::Best)
    ///     .opponent_role(Role::Jungle)
    ///     .min_games(100)
    ///     .limit(10);
    /// let best = client.god_matchups("god_87", Rank::Master, options).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn god_matchups(
        &self,
        god: impl AsRef<str>,
        rank: Rank,
        options: GodMatchupsOptions,
    ) -> Request<GodMatchups> {
        let mut query = vec![("rank", rank.as_str().to_owned())];
        if let Some(role) = &options.role {
            query.push(("role", role.as_str().to_owned()));
        }
        if let Some(window) = &options.window {
            query.push(("window", window.as_str().to_owned()));
        }
        if let Some(opponent) = options.opponent {
            query.push(("opponent", opponent));
        }
        if let Some(opponent_role) = &options.opponent_role {
            query.push(("opponentRole", opponent_role.as_str().to_owned()));
        }
        if let Some(min_games) = options.min_games {
            query.push(("minGames", min_games.to_string()));
        }
        if let Some(limit) = options.limit {
            query.push(("limit", limit.to_string()));
        }
        if let Some(order) = options.order {
            query.push(("order", order.as_str().to_owned()));
        }
        if let Some(release) = options.release {
            query.push(("release", release));
        }
        let decode: Decode<GodMatchups> = |response| {
            Box::pin(async {
                let (data, meta, response) =
                    decode::<GodMatchupsData, GodMatchupsMeta>(response).await?;
                Ok(response.with_data(meta.into_matchups(data)))
            })
        };
        let path = format!("/v1/stats/gods/{}/matchups", path_segment(god.as_ref()));
        Request::new(self, path, query, decode)
    }

    /// List the game's patches, newest first: when each started and ended,
    /// and which of them the release holds stats and kept builds for.
    ///
    /// A patch with [`stats_window`](Patch::stats_window) set can be used as
    /// a stats window; one with [`recent_builds`](Patch::recent_builds) set
    /// has kept builds. The live patch is the one without an
    /// [`ends_at`](Patch::ends_at).
    ///
    /// Set [`PatchesOptions::release`] to pin the request to the release a
    /// manifest named. Once the API moves to a newer release, a pinned
    /// request fails with HTTP status 410: read the manifest again.
    ///
    /// To revalidate a list you kept, add
    /// [`if_none_match`](Request::if_none_match) with its `ETag`.
    ///
    /// ```no_run
    /// # async fn run() -> Result<(), smitebrain_api::Error> {
    /// use smitebrain_api::PatchesOptions;
    ///
    /// let client = smitebrain_api::Client::new();
    /// let patches = client.patches(PatchesOptions::default()).await?;
    /// println!("release {}", patches.release);
    /// for patch in &patches.data {
    ///     println!(
    ///         "{} {} from {} stats: {} builds: {}",
    ///         patch.id, patch.name, patch.starts_at, patch.stats_window, patch.recent_builds
    ///     );
    /// }
    ///
    /// // The same list, pinned to the release the manifest names.
    /// let manifest = client.manifest().await?;
    /// let pinned = PatchesOptions::new().release(manifest.release);
    /// let patches = client.patches(pinned).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn patches(&self, options: PatchesOptions) -> Request<Vec<Patch>> {
        let mut query = Vec::new();
        if let Some(release) = options.release {
            query.push(("release", release));
        }
        self.get("/v1/patches", query)
    }

    /// Read the ranked ladder from the lowest rank to the highest, or the
    /// ranks that contain one Skill Rating (SR).
    ///
    /// Unset, [`RanksOptions::sr`] gives the whole ladder. Set, it gives
    /// only the ranks whose SR range contains that value. That is usually
    /// one rank, but Demigod and Deity share a range, so a high SR can
    /// match both: Deity also needs a leaderboard place, which
    /// [`top_players`](LadderRank::top_players) gives.
    ///
    /// Each rank names the stats rank floor that covers it in
    /// [`stats_rank`](LadderRank::stats_rank), which is how to find the
    /// [`Rank`] to ask stats for from a player's SR.
    ///
    /// Set [`RanksOptions::release`] to pin the request to the release a
    /// manifest named. Once the API moves to a newer release, a pinned
    /// request fails with HTTP status 410: read the manifest again.
    ///
    /// To revalidate a ladder you kept, add
    /// [`if_none_match`](Request::if_none_match) with its `ETag`.
    ///
    /// ```no_run
    /// # async fn run() -> Result<(), smitebrain_api::Error> {
    /// use smitebrain_api::RanksOptions;
    ///
    /// let client = smitebrain_api::Client::new();
    /// let ladder = client.ranks(RanksOptions::default()).await?;
    /// println!("release {}", ladder.release);
    /// for rank in &ladder.data {
    ///     println!("{} {} from {} SR", rank.order, rank.name, rank.min_sr);
    /// }
    ///
    /// // Which rank is 4,500 SR, and which stats cover it?
    /// let matching = client.ranks(RanksOptions::new().sr(4500)).await?;
    /// for rank in &matching.data {
    ///     println!("{} (stats floor: {:?})", rank.name, rank.stats_rank);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn ranks(&self, options: RanksOptions) -> Request<Vec<LadderRank>> {
        let mut query = Vec::new();
        if let Some(release) = options.release {
            query.push(("release", release));
        }
        if let Some(sr) = options.sr {
            query.push(("sr", sr.to_string()));
        }
        self.get("/v1/ranks", query)
    }

    /// Search the catalogue for gods, items and aspects by name, slug, ID
    /// or effect text, to turn what a person typed into IDs.
    ///
    /// `query` is the text to look for, from 1 to 128 characters; it is
    /// percent-encoded for you. Names, slugs and IDs match first, then
    /// tooltip, keyword and stat text (`"anti heal"`). When nothing matches
    /// as typed, the API tries the spelling (`"wukogn"`) and then initials
    /// (`"bbs"`). [`SearchMatch::matched_on`](crate::SearchMatch::matched_on)
    /// says which of these found each match, and
    /// [`SearchMatch::kind`](crate::SearchMatch::kind) tells gods, aspects
    /// and the kinds of item apart.
    ///
    /// Everything in `options` is optional; what is left out is not sent, so
    /// the API's defaults apply: every kind of record, and at most 20
    /// matches. Set [`SearchOptions::release`] to pin the request to the
    /// release a manifest named. Once the API moves to a newer release, a
    /// pinned request fails with HTTP status 410: read the manifest again.
    ///
    /// A search that matches nothing is not an error: the result has no
    /// matches, and its [`notes`](SearchResults::notes) say so. The API
    /// requires the query text, so `query` must not be empty.
    ///
    /// To revalidate results you kept, add
    /// [`if_none_match`](Request::if_none_match) with their `ETag`.
    ///
    /// ```no_run
    /// # async fn run() -> Result<(), smitebrain_api::Error> {
    /// use smitebrain_api::{SearchOptions, SearchType, SuggestionType};
    ///
    /// let client = smitebrain_api::Client::new();
    ///
    /// // Whatever "ach" names, with the API's defaults.
    /// let results = client.search("ach", SearchOptions::default()).await?.data;
    /// for found in &results.matches {
    ///     match found.kind {
    ///         SuggestionType::God => println!("god {} is {}", found.name, found.id),
    ///         _ => println!("{:?} {} is {}", found.kind, found.name, found.id),
    ///     }
    /// }
    /// if results.matches.is_empty() {
    ///     for note in &results.notes {
    ///         println!("{}", note.message);
    ///     }
    /// }
    ///
    /// // The five best items and relics with an anti-heal effect.
    /// let options = SearchOptions::new()
    ///     .types([SearchType::Item, SearchType::Relic])
    ///     .limit(5);
    /// let anti_heal = client.search("anti heal", options).await?.data;
    /// for found in &anti_heal.matches {
    ///     println!("{}: {:?}", found.name, found.excerpt);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn search(
        &self,
        query: impl Into<String>,
        options: SearchOptions,
    ) -> Request<SearchResults> {
        let mut query = vec![("q", query.into())];
        if let Some(types) = options.types.filter(|types| !types.is_empty()) {
            let types: Vec<&str> = types.iter().map(SearchType::as_str).collect();
            query.push(("type", types.join(",")));
        }
        if let Some(limit) = options.limit {
            query.push(("limit", limit.to_string()));
        }
        if let Some(release) = options.release {
            query.push(("release", release));
        }
        let decode: Decode<SearchResults> = |response| {
            Box::pin(async {
                let (matches, meta, response) = decode::<_, SearchMeta>(response).await?;
                Ok(response.with_data(meta.into_results(matches)))
            })
        };
        Request::new(self, "/v1/search", query, decode)
    }

    /// Fetch the name index: the ID, kind, slug and display name of every
    /// god, item and aspect, without profiles or stats.
    ///
    /// Keep the result to resolve names to IDs offline, instead of calling
    /// [`search`](Self::search) for each one. An aspect's row also names
    /// the god it belongs to. [`NameEntry::kind`](crate::NameEntry::kind)
    /// tells gods, aspects and the kinds of item apart.
    ///
    /// Set [`NamesOptions::release`] to pin the request to the release a
    /// manifest named. Once the API moves to a newer release, a pinned
    /// request fails with HTTP status 410: read the manifest again.
    ///
    /// To revalidate an index you kept, add
    /// [`if_none_match`](Request::if_none_match) with its `ETag`.
    ///
    /// ```no_run
    /// # async fn run() -> Result<(), smitebrain_api::Error> {
    /// use smitebrain_api::{NamesOptions, SuggestionType};
    ///
    /// let client = smitebrain_api::Client::new();
    /// let names = client.names(NamesOptions::default()).await?.data;
    ///
    /// let typed = "achilles";
    /// let god = names.iter().find(|entry| {
    ///     entry.kind == SuggestionType::God && entry.name.eq_ignore_ascii_case(typed)
    /// });
    /// if let Some(god) = god {
    ///     println!("{} is {}", god.name, god.id);
    /// }
    ///
    /// // Pinned to the release the manifest names.
    /// let manifest = client.manifest().await?;
    /// let options = NamesOptions::new().release(manifest.release);
    /// let pinned = client.names(options).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn names(&self, options: NamesOptions) -> Request<Vec<NameEntry>> {
        let mut query = Vec::new();
        if let Some(release) = options.release {
            query.push(("release", release));
        }
        self.get("/v1/names", query)
    }

    /// Fetch rank trends: how each god's results change from the lowest SR
    /// band to the highest, for finding the gods that rise or fall with
    /// rank.
    ///
    /// Each god comes with its results in three SR bands that do not overlap
    /// (Obsidian only, Master only, Demigod and above), its results at the
    /// three rank floors, and a
    /// [`band_delta`](crate::RankTrend::band_delta): the top band's win rate
    /// minus the bottom band's.
    ///
    /// The endpoint takes no rank. Everything in `options` is optional; what
    /// is left out is not sent, so the API's defaults apply: all roles, the
    /// last 30 days (not the current patch, as other stats default to), at
    /// least 50 games in each end band for a band delta, every god, most
    /// games first. Ordering by [`Rise`](crate::RankTrendsOrder::Rise) or
    /// [`Fall`](crate::RankTrendsOrder::Fall) leaves out gods without a band
    /// delta.
    ///
    /// ```no_run
    /// # async fn run() -> Result<(), smitebrain_api::Error> {
    /// use smitebrain_api::{RankTrendsOptions, RankTrendsOrder, Role};
    ///
    /// let client = smitebrain_api::Client::new();
    ///
    /// // The ten mid laners that gain the most win rate at the top.
    /// let options = RankTrendsOptions::new()
    ///     .role(Role::Mid)
    ///     .order(RankTrendsOrder::Rise)
    ///     .limit(10);
    /// let trends = client.rank_trends(options).await?;
    /// for god in &trends.data.gods {
    ///     let name = trends.data.names.get(&god.god).map_or("?", String::as_str);
    ///     if let Some(delta) = god.band_delta {
    ///         println!("{name}: {:+.1} points", delta * 100.0);
    ///     }
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn rank_trends(&self, options: RankTrendsOptions) -> Request<RankTrends> {
        let mut query = Vec::new();
        if let Some(role) = &options.role {
            query.push(("role", role.as_str().to_owned()));
        }
        if let Some(window) = &options.window {
            query.push(("window", window.as_str().to_owned()));
        }
        if let Some(min_games) = options.min_games {
            query.push(("minGames", min_games.to_string()));
        }
        if let Some(limit) = options.limit {
            query.push(("limit", limit.to_string()));
        }
        if let Some(order) = options.order {
            query.push(("order", order.as_str().to_owned()));
        }
        if let Some(release) = options.release {
            query.push(("release", release));
        }
        let decode: Decode<RankTrends> = |response| {
            Box::pin(async {
                let (gods, meta, response) = decode::<_, RankTrendsMeta>(response).await?;
                Ok(response.with_data(meta.into_trends(gods)))
            })
        };
        Request::new(self, "/v1/stats/ranks", query, decode)
    }

    /// Fetch patch trends: how each god's win rate and pick rate changed
    /// from the previous patch to the current one, for finding the risers
    /// and fallers of a patch.
    ///
    /// Each god comes with its record on both patches and the change
    /// between them. A change is not a patch note: it can come from the
    /// patch, from who plays the god, or from chance.
    ///
    /// The API requires `rank`. Everything in `options` is optional; what is
    /// left out is not sent, so the API's defaults apply: all roles, every
    /// god with at least 100 games on each patch, biggest win-rate gains
    /// first. The endpoint takes no window. Set
    /// [`god`](PatchTrendsOptions::god) to see one god even below the
    /// minimum.
    ///
    /// When the previous patch has no stats the list is empty. While the
    /// current patch's stats are not computed yet, the request fails with
    /// HTTP status 503 and
    /// [`ErrorCode::StatsPending`](crate::ErrorCode::StatsPending).
    ///
    /// ```no_run
    /// # async fn run() -> Result<(), smitebrain_api::Error> {
    /// use smitebrain_api::{PatchTrendsOptions, PatchTrendsOrder, Rank, RoleFilter};
    ///
    /// let client = smitebrain_api::Client::new();
    ///
    /// // The ten biggest win-rate drops at Master and above.
    /// let options = PatchTrendsOptions::new()
    ///     .order(PatchTrendsOrder::Fall)
    ///     .limit(10);
    /// let trends = client.patch_trends(Rank::Master, options).await?;
    /// for god in &trends.data.gods {
    ///     let name = trends.data.names.get(&god.god).map_or("?", String::as_str);
    ///     if let Some(delta) = god.win_rate_delta {
    ///         println!("{name}: {:+.1} points", delta * 100.0);
    ///     }
    /// }
    ///
    /// // One god in its main role, however few games it has.
    /// let options = PatchTrendsOptions::new().god("Thor").role(RoleFilter::Main);
    /// let thor = client.patch_trends(Rank::Master, options).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn patch_trends(&self, rank: Rank, options: PatchTrendsOptions) -> Request<PatchTrends> {
        let mut query = vec![("rank", rank.as_str().to_owned())];
        if let Some(role) = &options.role {
            query.push(("role", role.as_str().to_owned()));
        }
        if let Some(god) = options.god {
            query.push(("god", god));
        }
        if let Some(min_games) = options.min_games {
            query.push(("minGames", min_games.to_string()));
        }
        if let Some(limit) = options.limit {
            query.push(("limit", limit.to_string()));
        }
        if let Some(order) = options.order {
            query.push(("order", order.as_str().to_owned()));
        }
        if let Some(release) = options.release {
            query.push(("release", release));
        }
        let decode: Decode<PatchTrends> = |response| {
            Box::pin(async {
                let (gods, meta, response) = decode::<_, PatchTrendsMeta>(response).await?;
                Ok(response.with_data(meta.into_trends(gods)))
            })
        };
        Request::new(self, "/v1/stats/patches", query, decode)
    }

    /// Fetch the recent builds of every god in one call: what players ended
    /// real ranked Conquest matches holding, grouped by god.
    ///
    /// This is a large response (about 12 MB at Master and above) and counts
    /// toward the bulk limit of 30 requests per minute, which it shares with
    /// the other bulk endpoints. Keep the result rather than fetching it
    /// repeatedly; to check a kept one without downloading it again, add
    /// [`if_none_match`](Request::if_none_match) with its `ETag`. For one
    /// god, use [`god_recent_builds`](Self::god_recent_builds) instead.
    ///
    /// The API requires `rank`. Everything in `options` is optional; what is
    /// left out is not sent, so the API's defaults apply: all roles and the
    /// last 30 days. The API keeps only the newest builds per god, rank and
    /// role, and none older than 30 days.
    ///
    /// Each [`RecentBuild`](crate::RecentBuild) lists its equipment in
    /// display order (aspect, starter, relic, main inventory by position,
    /// curios), not in the order it was bought, which the API does not know.
    ///
    /// The manifest lists a URL for this endpoint per rank, under
    /// [`BulkUrls::recent_builds`](crate::BulkUrls::recent_builds). This
    /// method makes the same request when given that rank and the manifest's
    /// release as the pin. Once the API moves to a newer release, a pinned
    /// request fails with HTTP status 410: read the manifest again.
    ///
    /// Before the builds of a release are published, the API answers with
    /// HTTP status 503 and
    /// [`ErrorCode::BuildsPending`](crate::ErrorCode::BuildsPending).
    ///
    /// ```no_run
    /// # async fn run() -> Result<(), smitebrain_api::Error> {
    /// use smitebrain_api::{BulkRecentBuildsOptions, Rank, Role, StatsWindow};
    ///
    /// let client = smitebrain_api::Client::new();
    ///
    /// // Every god at Master and above, with the API's defaults.
    /// let builds = client
    ///     .bulk_recent_builds(Rank::Master, BulkRecentBuildsOptions::default())
    ///     .await?;
    /// for god in &builds.data.gods {
    ///     let name = builds.data.names.get(&god.god).map_or("?", String::as_str);
    ///     println!("{name}: {} builds", god.builds.len());
    /// }
    ///
    /// // Supports only, over the last week, pinned to the manifest's release.
    /// let manifest = client.manifest().await?;
    /// let options = BulkRecentBuildsOptions::new()
    ///     .role(Role::Support)
    ///     .window(StatsWindow::Days7)
    ///     .release(manifest.release);
    /// let supports = client.bulk_recent_builds(Rank::Master, options).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn bulk_recent_builds(
        &self,
        rank: Rank,
        options: BulkRecentBuildsOptions,
    ) -> Request<RecentBuildsList> {
        let mut query = vec![("rank", rank.as_str().to_owned())];
        if let Some(role) = &options.role {
            query.push(("role", role.as_str().to_owned()));
        }
        if let Some(window) = &options.window {
            query.push(("window", window.as_str().to_owned()));
        }
        if let Some(release) = options.release {
            query.push(("release", release));
        }
        let decode: Decode<RecentBuildsList> = |response| {
            Box::pin(async {
                let (gods, meta, response) = decode::<_, BuildsMeta>(response).await?;
                Ok(response.with_data(meta.into_list(gods)))
            })
        };
        Request::new(self, "/v1/recent-builds", query, decode)
    }

    /// Fetch one god's recent builds: what players ended real ranked
    /// Conquest matches holding on that god, newest first.
    ///
    /// `god` identifies the god. Prefer its ID (`"god_87"`), which never
    /// changes; a slug (`"thor"`, current or reserved) and the display name
    /// (`"Thor"`, `"Hua Mulan"`) work too, as does a partial name when it
    /// matches whole words of exactly one god. Matching ignores case. The
    /// identifier is percent-encoded for you, and it must not be empty. An
    /// identifier that matches no god fails with HTTP status 404.
    ///
    /// The API requires `rank`. Everything in `options` is optional; what is
    /// left out is not sent, so the API's defaults apply: all roles, the
    /// last 30 days, wins and losses, and every kept build. The API keeps
    /// only the newest builds per god, rank and role, and none older than 30
    /// days.
    ///
    /// Each [`RecentBuild`](crate::RecentBuild) lists its equipment in
    /// display order (aspect, starter, relic, main inventory by position,
    /// curios), not in the order it was bought, which the API does not know.
    ///
    /// Set [`GodRecentBuildsOptions::release`] to pin the request to the
    /// release a manifest named. Once the API moves to a newer release, a
    /// pinned request fails with HTTP status 410: read the manifest again.
    /// Before the builds of a release are published, the API answers with
    /// HTTP status 503 and
    /// [`ErrorCode::BuildsPending`](crate::ErrorCode::BuildsPending).
    ///
    /// To revalidate builds you kept, add
    /// [`if_none_match`](Request::if_none_match) with their `ETag`.
    ///
    /// ```no_run
    /// # async fn run() -> Result<(), smitebrain_api::Error> {
    /// use smitebrain_api::{BuildResultFilter, GodRecentBuildsOptions, Rank, RoleFilter};
    ///
    /// let client = smitebrain_api::Client::new();
    ///
    /// // Loki's four newest winning builds in his main role.
    /// let options = GodRecentBuildsOptions::new()
    ///     .role(RoleFilter::Main)
    ///     .result(BuildResultFilter::Win)
    ///     .limit(4);
    /// let loki = client.god_recent_builds("Loki", Rank::Master, options).await?;
    /// let name = |id: &str| loki.data.names.get(id).map_or("?", String::as_str).to_owned();
    /// for build in &loki.data.builds {
    ///     println!("{} ({}, {:?})", build.played_on, build.role.as_str(), build.patch);
    ///     for equipment in &build.equipment {
    ///         match &equipment.item {
    ///             Some(item) => println!("  {}: {}", equipment.slot.as_str(), name(item)),
    ///             None => println!("  {}: not identified", equipment.slot.as_str()),
    ///         }
    ///     }
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn god_recent_builds(
        &self,
        god: impl AsRef<str>,
        rank: Rank,
        options: GodRecentBuildsOptions,
    ) -> Request<GodRecentBuilds> {
        let mut query = vec![("rank", rank.as_str().to_owned())];
        if let Some(role) = &options.role {
            query.push(("role", role.as_str().to_owned()));
        }
        if let Some(window) = &options.window {
            query.push(("window", window.as_str().to_owned()));
        }
        if let Some(result) = options.result {
            query.push(("result", result.as_str().to_owned()));
        }
        if let Some(limit) = options.limit {
            query.push(("limit", limit.to_string()));
        }
        if let Some(release) = options.release {
            query.push(("release", release));
        }
        let decode: Decode<GodRecentBuilds> = |response| {
            Box::pin(async {
                let (data, meta, response) = decode::<_, BuildsMeta>(response).await?;
                Ok(response.with_data(meta.into_god_builds(data)))
            })
        };
        let path = format!("/v1/recent-builds/{}", path_segment(god.as_ref()));
        Request::new(self, path, query, decode)
    }

    /// Fetch item stats by equipment slot for one ranked Conquest cohort:
    /// how often each starter, relic, curio and core item is held, and how
    /// its holders fare.
    ///
    /// The API requires `rank`. Everything in `options` is optional; what is
    /// left out is not sent, so the API's defaults apply: all roles, the
    /// current patch, every item slot, sorted by use rate, with no minimum
    /// number of games and no limit. The core slot lists finished (tier 3)
    /// items only, unless [`ItemStatsOptions::include_components`] asks for
    /// the rest.
    ///
    /// A starter and its upgrade share one row, under the base starter.
    /// Aspects are not items here. Item win rates favour long, won games, so
    /// compare items within a slot.
    ///
    /// Set [`ItemStatsOptions::effect`] to find equipment by what it does,
    /// such as `"anti heal"`; each row then carries an excerpt of the
    /// matching text.
    ///
    /// ```no_run
    /// # async fn run() -> Result<(), smitebrain_api::Error> {
    /// use smitebrain_api::{ItemSlotFilter, ItemStatsOptions, ItemStatsSort, Rank, Role};
    ///
    /// let client = smitebrain_api::Client::new();
    ///
    /// // Every slot at Master and above, with the API's defaults.
    /// let stats = client
    ///     .item_stats(Rank::Master, ItemStatsOptions::default())
    ///     .await?;
    /// for row in &stats.data.items {
    ///     let name = stats.data.names.get(&row.item).map_or("?", String::as_str);
    ///     println!("{} {name}: used in {:?} of games", row.slot.as_str(), row.use_rate);
    /// }
    ///
    /// // The ten core items junglers win most with, small samples discounted.
    /// let options = ItemStatsOptions::new()
    ///     .role(Role::Jungle)
    ///     .slot(ItemSlotFilter::Core)
    ///     .sort(ItemStatsSort::WinRateLowerBound)
    ///     .min_games(50)
    ///     .limit(10);
    /// let best = client.item_stats(Rank::Master, options).await?;
    ///
    /// // Equipment that cuts healing, in any slot.
    /// let options = ItemStatsOptions::new().effect("anti heal");
    /// let anti_heal = client.item_stats(Rank::Master, options).await?;
    /// for row in &anti_heal.data.items {
    ///     println!("{}: {:?}", row.item, row.excerpt);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn item_stats(&self, rank: Rank, options: ItemStatsOptions) -> Request<ItemStatsList> {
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
        if let Some(slot) = options.slot {
            query.push(("slot", slot.as_str().to_owned()));
        }
        if let Some(effect) = options.effect {
            query.push(("effect", effect));
        }
        if let Some(min_games) = options.min_games {
            query.push(("minGames", min_games.to_string()));
        }
        if let Some(limit) = options.limit {
            query.push(("limit", limit.to_string()));
        }
        if let Some(include_components) = options.include_components {
            query.push(("includeComponents", include_components.to_string()));
        }
        if let Some(release) = options.release {
            query.push(("release", release));
        }
        let decode: Decode<ItemStatsList> = |response| {
            Box::pin(async {
                let (items, meta, response) = decode::<_, ItemStatsMeta>(response).await?;
                Ok(response.with_data(meta.into_list(items)))
            })
        };
        Request::new(self, "/v1/stats/items", query, decode)
    }

    /// Fetch one item's stats for one ranked Conquest cohort: its record in
    /// each equipment slot it is held in, its place among that slot's
    /// items, and up to ten gods that hold it most.
    ///
    /// `item` identifies the item. Prefer its ID (`"item_2"`), which never
    /// changes; a slug (`"bloodforge"`, current or reserved) and the display
    /// name (`"Bumba's Hammer"`) work too, as does a partial name when it
    /// matches whole words of exactly one item. Matching ignores case. The
    /// identifier is percent-encoded for you, and it must not be empty. An
    /// identifier that matches nothing fails with HTTP status 404.
    ///
    /// The API requires `rank`. Everything in `options` is optional; what is
    /// left out is not sent, so the API's defaults apply: all roles and the
    /// current patch.
    ///
    /// A starter upgrade shares its base starter's stats: the answer is the
    /// base starter's, and [`ItemUsageStats::requested`](crate::ItemUsageStats::requested) names the upgrade
    /// that was asked for. An aspect ID (`"aspect_54"`) or name works as
    /// well; an aspect has no slots, so its answer fills
    /// [`ItemUsageStats::aspects`](crate::ItemUsageStats::aspects) instead, comparing it with the same god's
    /// games without an aspect.
    ///
    /// ```no_run
    /// # async fn run() -> Result<(), smitebrain_api::Error> {
    /// use smitebrain_api::{ItemStatsDetailOptions, Rank, Role, StatsWindow};
    ///
    /// let client = smitebrain_api::Client::new();
    ///
    /// // One item at Master and above, with the API's defaults.
    /// let stats = client
    ///     .item_stats_detail("Bloodforge", Rank::Master, ItemStatsDetailOptions::default())
    ///     .await?;
    /// let name = |id: &str| stats.data.names.get(id).map_or("?", String::as_str).to_owned();
    /// let item = &stats.data.item;
    /// for slot in &item.slots {
    ///     println!(
    ///         "{} is number {} of {} in the {} slot: {:?} over {} games",
    ///         name(&item.item),
    ///         slot.slot_rank,
    ///         slot.slot_items,
    ///         slot.stats.slot.as_str(),
    ///         slot.stats.win_rate,
    ///         slot.stats.games,
    ///     );
    /// }
    /// for god in item.gods.iter().flatten() {
    ///     println!("{}: in {:?} of its games", name(&god.god), god.use_rate);
    /// }
    ///
    /// // The same item for junglers over the last 30 days.
    /// let options = ItemStatsDetailOptions::new()
    ///     .role(Role::Jungle)
    ///     .window(StatsWindow::Days30);
    /// let stats = client.item_stats_detail("item_11", Rank::Master, options).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn item_stats_detail(
        &self,
        item: impl AsRef<str>,
        rank: Rank,
        options: ItemStatsDetailOptions,
    ) -> Request<ItemStatsDetail> {
        let mut query = vec![("rank", rank.as_str().to_owned())];
        if let Some(role) = &options.role {
            query.push(("role", role.as_str().to_owned()));
        }
        if let Some(window) = &options.window {
            query.push(("window", window.as_str().to_owned()));
        }
        if let Some(release) = options.release {
            query.push(("release", release));
        }
        let decode: Decode<ItemStatsDetail> = |response| {
            Box::pin(async {
                let (item, meta, response) = decode::<_, ItemStatsDetailMeta>(response).await?;
                Ok(response.with_data(meta.into_detail(item)))
            })
        };
        let path = format!("/v1/stats/items/{}", path_segment(item.as_ref()));
        Request::new(self, path, query, decode)
    }

    /// Fetch aspect stats: how each god performs with its aspect, next to how
    /// the same god performs without it, to show whether the aspect is worth
    /// taking.
    ///
    /// Each [`AspectStats`](crate::AspectStats) row carries the record with
    /// the aspect, the record without it and the `delta` between the two win
    /// rates. Check the games on both sides before quoting a delta: an
    /// aspect few players take makes for a small sample.
    ///
    /// The API requires `rank`. Everything in `options` is optional; what is
    /// left out is not sent, so the API's defaults apply: every god, all
    /// roles, the current patch, most used first, and every aspect.
    ///
    /// ```no_run
    /// # async fn run() -> Result<(), smitebrain_api::Error> {
    /// use smitebrain_api::{AspectStatsOptions, AspectStatsOrder, Rank, RoleFilter};
    ///
    /// let client = smitebrain_api::Client::new();
    ///
    /// // The aspects that help most at Master and above.
    /// let options = AspectStatsOptions::new().order(AspectStatsOrder::Best);
    /// let aspects = client.aspect_stats(Rank::Master, options).await?;
    /// let name = |id: &str| aspects.data.names.get(id).map_or("?", String::as_str).to_owned();
    /// for row in &aspects.data.aspects {
    ///     println!(
    ///         "{} ({}): {:?} over {} games, {:?} over {} games without it, delta {:?}",
    ///         name(&row.aspect),
    ///         name(&row.god),
    ///         row.win_rate,
    ///         row.games,
    ///         row.without_aspect.win_rate,
    ///         row.without_aspect.games,
    ///         row.delta,
    ///     );
    /// }
    ///
    /// // One god's aspect, in that god's main role.
    /// let options = AspectStatsOptions::new().god("Thor").role(RoleFilter::Main);
    /// let thor = client.aspect_stats(Rank::Master, options).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn aspect_stats(
        &self,
        rank: Rank,
        options: AspectStatsOptions,
    ) -> Request<AspectStatsList> {
        let mut query = vec![("rank", rank.as_str().to_owned())];
        if let Some(role) = &options.role {
            query.push(("role", role.as_str().to_owned()));
        }
        if let Some(window) = &options.window {
            query.push(("window", window.as_str().to_owned()));
        }
        if let Some(god) = options.god {
            query.push(("god", god));
        }
        if let Some(order) = options.order {
            query.push(("order", order.as_str().to_owned()));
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
        let decode: Decode<AspectStatsList> = |response| {
            Box::pin(async {
                let (aspects, meta, response) = decode::<_, AspectStatsMeta>(response).await?;
                Ok(response.with_data(meta.into_list(aspects)))
            })
        };
        Request::new(self, "/v1/stats/aspects", query, decode)
    }

    /// Find the best picks for a role against one to five named opponents:
    /// the question a counter-pick or draft tool asks.
    ///
    /// Each [`CounterPick`](crate::CounterPick) is a god with its own record
    /// in `role`, its record against each named opponent in `matchups`, and
    /// in `against` the figures it is ranked by: the win rate, its bounds
    /// and the number of games of the matchup with the fewest games. An
    /// opponent counts whatever role it is played in.
    ///
    /// The API requires all three arguments. `rank` is the rank floor,
    /// `role` is the role of the god to pick, and `opponents` holds the
    /// enemy gods. [`Opponents`] can only hold one to five gods, so the
    /// bound is checked when it is built, with
    /// [`Opponents::new`], and not by this method.
    ///
    /// Everything in `options` is optional; what is left out is not sent,
    /// so the API's defaults apply: the last 30 days (not the current
    /// patch), best first, at least 30 games against each opponent, and
    /// every pick.
    ///
    /// ```no_run
    /// # async fn run() -> Result<(), Box<dyn std::error::Error>> {
    /// use smitebrain_api::{CounterPickOptions, CounterPickOrder, Opponents, Rank, Role};
    ///
    /// let client = smitebrain_api::Client::new();
    ///
    /// // The enemy team has picked these three. Who do I play in mid?
    /// let opponents = Opponents::new(["Thor", "Anubis", "Ymir"])?;
    /// let picks = client
    ///     .counter_picks(Rank::Master, Role::Mid, opponents.clone(), CounterPickOptions::default())
    ///     .await?;
    /// for pick in &picks.data.picks {
    ///     let name = picks.data.names.get(&pick.god).map_or("?", String::as_str);
    ///     println!(
    ///         "{name}: {:?} over {} games (at least {:?})",
    ///         pick.against.win_rate, pick.against.games, pick.against.win_rate_lower_bound,
    ///     );
    /// }
    ///
    /// // The five picks that gain the most over their usual win rate.
    /// let options = CounterPickOptions::new()
    ///     .order(CounterPickOrder::Delta)
    ///     .limit(5);
    /// let picks = client
    ///     .counter_picks(Rank::Master, Role::Mid, opponents, options)
    ///     .await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn counter_picks(
        &self,
        rank: Rank,
        role: Role,
        opponents: Opponents,
        options: CounterPickOptions,
    ) -> Request<CounterPickList> {
        let mut query = vec![
            ("rank", rank.as_str().to_owned()),
            ("role", role.as_str().to_owned()),
            ("opponent", opponents.to_query_value()),
        ];
        if let Some(window) = &options.window {
            query.push(("window", window.as_str().to_owned()));
        }
        if let Some(order) = options.order {
            query.push(("order", order.as_str().to_owned()));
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
        let decode: Decode<CounterPickList> = |response| {
            Box::pin(async {
                let (picks, meta, response) = decode::<_, CounterPickMeta>(response).await?;
                Ok(response.with_data(meta.into_list(picks)))
            })
        };
        Request::new(self, "/v1/stats/matchups", query, decode)
    }

    /// A request for an endpoint whose `meta` this crate reads only the
    /// release from.
    fn get<T: DeserializeOwned + Send + 'static>(
        &self,
        path: impl Into<Cow<'static, str>>,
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
                self.http_get(url)
            }
            // Let reqwest report a base URL it cannot use.
            Err(_) => self.http_get(url),
        }
    }

    /// The retry policy requests made by this client follow, if any.
    pub(crate) fn retry_policy(&self) -> Option<RetryPolicy> {
        self.retry
    }

    /// A GET carrying this client's `User-Agent`. Set per request, so that
    /// it is also sent through a caller-supplied `reqwest` client.
    pub(crate) fn http_get<U: reqwest::IntoUrl>(&self, url: U) -> reqwest::RequestBuilder {
        self.http
            .get(url)
            .header(reqwest::header::USER_AGENT, self.user_agent.as_str())
    }
}

impl Default for Client {
    fn default() -> Self {
        Self::new()
    }
}

/// Configures and builds a [`Client`].
///
/// ```
/// use std::time::Duration;
///
/// # fn main() -> Result<(), reqwest::Error> {
/// let http = reqwest::Client::builder()
///     .timeout(Duration::from_secs(10))
///     .build()?;
/// let client = smitebrain_api::Client::builder()
///     .http_client(http)
///     .user_agent_suffix("my-tier-list/1.2")
///     .build();
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, Default)]
pub struct ClientBuilder {
    base_url: Option<String>,
    http: Option<reqwest::Client>,
    user_agent_suffix: Option<String>,
    retry: Option<RetryPolicy>,
}

impl ClientBuilder {
    /// Send requests to a different server, such as a local mock in tests.
    /// A trailing slash is ignored.
    ///
    /// ```
    /// let client = smitebrain_api::Client::builder()
    ///     .base_url("http://127.0.0.1:8080")
    ///     .build();
    /// ```
    pub fn base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = Some(base_url.into());
        self
    }

    /// Send requests through your own `reqwest` client, to control proxies,
    /// timeouts, TLS and anything else `reqwest` can configure. Without
    /// this, a `reqwest::Client::new()` is used.
    ///
    /// Everything set on the supplied client applies, with one exception:
    /// the `User-Agent`. This crate sets its own on every request (see
    /// [`DEFAULT_USER_AGENT`]), which replaces a user agent or default
    /// `User-Agent` header configured on the supplied client. To identify
    /// your application, use [`user_agent_suffix`](Self::user_agent_suffix).
    ///
    /// ```
    /// use std::time::Duration;
    ///
    /// # fn main() -> Result<(), reqwest::Error> {
    /// let http = reqwest::Client::builder()
    ///     .timeout(Duration::from_secs(10))
    ///     .connect_timeout(Duration::from_secs(3))
    ///     .build()?;
    /// let client = smitebrain_api::Client::builder().http_client(http).build();
    /// # Ok(())
    /// # }
    /// ```
    pub fn http_client(mut self, http: reqwest::Client) -> Self {
        self.http = Some(http);
        self
    }

    /// Append your application's name, and optionally its version and a
    /// contact URL, to the `User-Agent`, so that your application can be
    /// told apart from other users of this crate.
    ///
    /// The suffix follows the crate's own identification after a space; the
    /// usual form is `name/version`. Surrounding whitespace is trimmed and
    /// characters that are not printable ASCII are dropped, because an HTTP
    /// header cannot carry them. A suffix that is empty after that adds
    /// nothing.
    ///
    /// ```
    /// // Sends "smitebrain-api/<version> (+<repository>) my-tier-list/1.2".
    /// let client = smitebrain_api::Client::builder()
    ///     .user_agent_suffix("my-tier-list/1.2")
    ///     .build();
    /// ```
    pub fn user_agent_suffix(mut self, suffix: impl Into<String>) -> Self {
        self.user_agent_suffix = Some(suffix.into());
        self
    }

    /// Switch on automatic retry: a request that fails in a way that can
    /// clear by itself is sent again, up to the policy's maximum number of
    /// attempts. Without this the client never retries, and every failure
    /// goes straight to the caller.
    ///
    /// With a policy set:
    ///
    /// - Rate limiting (HTTP 429) and any other error the API flags
    ///   `retryable` are retried. So are a 502, 503 or 504 that came
    ///   without the API's problem body, and a request that got no complete
    ///   answer: a connection that could not be made or was dropped, or a
    ///   timeout. Nothing else is: not found, an invalid parameter, an
    ///   expired release pin and decode failures go to the caller after one
    ///   request.
    /// - Before a retry the client waits for the response's `Retry-After`,
    ///   which the API sends with every 429. Without that header it backs
    ///   off, 500 ms at first and doubling each time.
    /// - No single wait exceeds the policy's
    ///   [`max_wait`](RetryPolicy::max_wait), 60 seconds by default. If the
    ///   API asks for longer, the error is returned instead.
    /// - When the attempts run out, the caller gets the last attempt's
    ///   error, unchanged.
    ///
    /// This applies to every request the client makes: endpoint methods,
    /// conditional requests made with
    /// [`if_none_match`](Request::if_none_match), and
    /// [`media`](Client::media) downloads. [`RetryPolicy`] has the details.
    ///
    /// # The API's limits
    ///
    /// The API allows 120 requests per minute per IP address across all its
    /// REST routes. The bulk endpoints (`/v1/gods`, `/v1/items`,
    /// `/v1/stats/god-details` and `/v1/recent-builds`) share a tighter 30
    /// per minute, which also counts toward the 120. Past a limit it answers
    /// 429 with a `Retry-After` header. Every attempt counts toward the
    /// limits, retries included, so retry makes a burst slower rather than
    /// cheaper: it is no substitute for keeping what you download and
    /// revalidating it with an `ETag`.
    ///
    /// Waiting uses the Tokio timer, so the runtime must have time enabled,
    /// as `#[tokio::main]` does.
    ///
    /// ```
    /// use smitebrain_api::{Client, RetryPolicy};
    ///
    /// // Each request is sent at most three times.
    /// let client = Client::builder().retry(RetryPolicy::new(3)).build();
    /// ```
    pub fn retry(mut self, policy: RetryPolicy) -> Self {
        self.retry = Some(policy);
        self
    }

    /// Build the client.
    ///
    /// ```
    /// let client = smitebrain_api::Client::builder().build();
    /// ```
    pub fn build(self) -> Client {
        let base_url = self.base_url.unwrap_or_else(|| DEFAULT_BASE_URL.to_owned());
        let mut user_agent = DEFAULT_USER_AGENT.to_owned();
        if let Some(suffix) = self.user_agent_suffix {
            let suffix: String = suffix
                .chars()
                .filter(|c| *c == ' ' || c.is_ascii_graphic())
                .collect();
            let suffix = suffix.trim();
            if !suffix.is_empty() {
                user_agent.push(' ');
                user_agent.push_str(suffix);
            }
        }
        Client {
            http: self.http.unwrap_or_default(),
            base_url: base_url.trim_end_matches('/').to_owned(),
            user_agent,
            retry: self.retry,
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
