use std::borrow::Cow;

use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::aspect_stats::AspectStatsMeta;
use crate::counter_picks::CounterPickMeta;
use crate::god_details::{GodDetailsListMeta, GodStatsDetailMeta};
use crate::item::{ItemMeta, path_segment};
use crate::request::Decode;
use crate::stats::GodStatsMeta;
use crate::{
    AspectStatsList, AspectStatsOptions, CounterPickList, CounterPickOptions, Opponents, Role,
};
use crate::{
    BulkGodDetailsOptions, Error, God, GodDetailsList, GodOptions, GodStatsDetail,
    GodStatsDetailOptions, GodStatsList, GodStatsOptions, GodsOptions, Item, ItemDetail,
    ItemOptions, ItemsOptions, Manifest, Rank, Request, Response,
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
        crate::MediaRequest::new(self.http_get(url.as_ref()))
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

    /// A GET carrying this client's `User-Agent`. Set per request, so that
    /// it is also sent through a caller-supplied `reqwest` client.
    fn http_get<U: reqwest::IntoUrl>(&self, url: U) -> reqwest::RequestBuilder {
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
