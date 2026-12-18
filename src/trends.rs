//! Trends across gods: how results move up the SR bands
//! (`GET /v1/stats/ranks`) and from the previous patch to the current one
//! (`GET /v1/stats/patches`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{Role, RoleFilter, RowCount, StatsSample, StatsWindow};

/// The order `GET /v1/stats/ranks` returns gods in.
///
/// ```
/// assert_eq!(smitebrain_api::RankTrendsOrder::Rise.as_str(), "rise");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RankTrendsOrder {
    /// Most games at Obsidian and above first. The API's default.
    Games,
    /// Largest [`band_delta`](RankTrend::band_delta) first: the gods that
    /// win more the higher the rank. Gods without a band delta are left out.
    Rise,
    /// Smallest [`band_delta`](RankTrend::band_delta) first: the gods that
    /// win less the higher the rank. Gods without a band delta are left out.
    Fall,
}

impl RankTrendsOrder {
    /// The value the API uses for this order, such as `"rise"`.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Games => "games",
            Self::Rise => "rise",
            Self::Fall => "fall",
        }
    }
}

/// Optional filters for [`Client::rank_trends`](crate::Client::rank_trends).
///
/// Every field is optional. A field left as `None` is not sent, so the API's
/// own default applies.
///
/// ```
/// use smitebrain_api::{RankTrendsOptions, RankTrendsOrder, Role, StatsWindow};
///
/// let options = RankTrendsOptions::new()
///     .role(Role::Mid)
///     .window(StatsWindow::Days14)
///     .order(RankTrendsOrder::Rise)
///     .min_games(100)
///     .limit(10);
/// assert_eq!(options.order, Some(RankTrendsOrder::Rise));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct RankTrendsOptions {
    /// Count only games played in this role. The API default is all roles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<Role>,
    /// The time window. The API default for this endpoint is the last 30
    /// days, not the current patch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<StatsWindow>,
    /// The games the Obsidian-only band and the Demigod+ band must each have
    /// for a god to get a [`band_delta`](RankTrend::band_delta), from 0 to
    /// 100,000. The API default is 50.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_games: Option<u32>,
    /// Return at most this many gods, from 1 to 500. The API default is
    /// every god.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// The order of the gods. The API default is most games first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<RankTrendsOrder>,
    /// Pin the request to this release ID, as read from the manifest, so
    /// that several requests return one consistent data set. Unpinned, the
    /// API answers from its current release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<String>,
}

impl RankTrendsOptions {
    /// No filters: the API's defaults apply.
    pub fn new() -> Self {
        Self::default()
    }

    /// Count only games played in this role.
    pub fn role(mut self, role: Role) -> Self {
        self.role = Some(role);
        self
    }

    /// Use this time window.
    pub fn window(mut self, window: StatsWindow) -> Self {
        self.window = Some(window);
        self
    }

    /// Require this many games in each end band for a band delta, from 0 to
    /// 100,000.
    pub fn min_games(mut self, min_games: u32) -> Self {
        self.min_games = Some(min_games);
        self
    }

    /// Return at most this many gods, from 1 to 500.
    pub fn limit(mut self, limit: u32) -> Self {
        self.limit = Some(limit);
        self
    }

    /// Return the gods in this order.
    pub fn order(mut self, order: RankTrendsOrder) -> Self {
        self.order = Some(order);
        self
    }

    /// Pin the request to this release ID, as read from the manifest.
    pub fn release(mut self, release: impl Into<String>) -> Self {
        self.release = Some(release.into());
        self
    }
}

/// How each god's results move up the ranks, as returned by
/// `GET /v1/stats/ranks`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct RankTrends {
    /// One entry per god with games in scope, in the requested order.
    pub gods: Vec<RankTrend>,
    /// When these stats were computed, as an RFC 3339 timestamp.
    #[serde(default)]
    pub computed_at: Option<String>,
    /// The role, window and minimum games the API applied.
    #[serde(default)]
    pub scope: Option<RankTrendsScope>,
    /// The whole cohort at each rank floor.
    #[serde(default)]
    pub samples: Option<RankTrendSamples>,
    /// How many gods passed the filters and how many were returned.
    #[serde(default)]
    pub count: Option<RowCount>,
    /// Display names of the god IDs in this response, keyed by ID.
    #[serde(default)]
    pub names: BTreeMap<String, String>,
}

/// What a rank trends response covers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct RankTrendsScope {
    /// The role counted, or `None` for all roles.
    #[serde(default)]
    pub role: Option<Role>,
    /// The time window.
    pub window: TrendWindow,
    /// The games each end band needed for a
    /// [`band_delta`](RankTrend::band_delta): the request's `min_games`, or
    /// the API's default.
    pub min_games: u32,
}

/// The cohort at each rank floor of a rank trends response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct RankTrendSamples {
    /// Obsidian and above.
    pub obsidian: StatsSample,
    /// Master and above.
    pub master: StatsSample,
    /// Demigod and above.
    pub demigod: StatsSample,
}

/// The time window a trends response was computed over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct TrendWindow {
    /// The window, as a request would name it.
    pub id: StatsWindow,
    /// The patch the window selects, such as `"ob50"`. `None` for a window
    /// of days, which can span several patches.
    #[serde(default)]
    pub patch: Option<String>,
    /// The inclusive start of the window, as an RFC 3339 timestamp.
    pub starts_at: String,
    /// The exclusive end of the window, as an RFC 3339 timestamp. For a
    /// window that is still open, this is when the stats were computed.
    pub ends_at: String,
    /// The IDs of the patches the window covers, oldest first.
    #[serde(default)]
    pub patches: Vec<String>,
}

/// One god's results by SR band and by rank floor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct RankTrend {
    /// God ID, such as `"god_87"`.
    pub god: String,
    /// The god's results in each SR band, lowest band first. Bands do not
    /// overlap: a game counts in exactly one.
    #[serde(default)]
    pub bands: Vec<RankTrendBand>,
    /// The Demigod+ band's win rate minus the Obsidian-only band's, from -1
    /// to 1: positive when the god wins more at the top. `None` unless both
    /// bands have a win rate and the minimum number of games.
    #[serde(default)]
    pub band_delta: Option<f64>,
    /// The god's results at each rank floor, from Obsidian and above to
    /// Demigod and above. Each floor includes every higher rank.
    #[serde(default)]
    pub floors: Vec<RankTrendFloor>,
}

/// An SR band: one rank's range without the ranks above it.
///
/// ```
/// assert_eq!(smitebrain_api::RankTrendBandId::DemigodPlus.as_str(), "demigod-plus");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum RankTrendBandId {
    /// Obsidian without Master and above.
    ObsidianOnly,
    /// Master without Demigod and above.
    MasterOnly,
    /// Demigod and everything above it, Deity included.
    DemigodPlus,
    /// A band this version of the crate does not know, as the API sent it.
    #[serde(untagged)]
    Unknown(String),
}

impl RankTrendBandId {
    /// The value the API uses for this band, such as `"obsidian-only"`.
    pub fn as_str(&self) -> &str {
        match self {
            Self::ObsidianOnly => "obsidian-only",
            Self::MasterOnly => "master-only",
            Self::DemigodPlus => "demigod-plus",
            Self::Unknown(band) => band,
        }
    }
}

/// A god's results in one SR band.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct RankTrendBand {
    /// Which band this is.
    pub band: RankTrendBandId,
    /// The lowest SR in the band.
    pub min_sr: u32,
    /// The highest SR in the band. `None` for the top band, which has no
    /// upper end.
    #[serde(default)]
    pub max_sr: Option<u32>,
    /// Player-games in the band.
    pub games: u64,
    /// How many of those games were won.
    pub wins: u64,
    /// Wins divided by games, from 0 to 1. `None` with no games.
    #[serde(default)]
    pub win_rate: Option<f64>,
    /// Lower end of the win rate's 95% Wilson interval. `None` with no games.
    #[serde(default)]
    pub win_rate_lower_bound: Option<f64>,
    /// Upper end of the win rate's 95% Wilson interval. `None` with no games.
    #[serde(default)]
    pub win_rate_upper_bound: Option<f64>,
}

/// A god's results at one rank floor: that rank and every rank above it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct RankTrendFloor {
    /// The rank floor.
    pub rank: TrendRank,
    /// Player-games at or above the floor.
    pub games: u64,
    /// How many of those games were won.
    pub wins: u64,
    /// Wins divided by games, from 0 to 1. `None` with no games.
    #[serde(default)]
    pub win_rate: Option<f64>,
    /// Lower end of the win rate's 95% Wilson interval. `None` with no games.
    #[serde(default)]
    pub win_rate_lower_bound: Option<f64>,
    /// Upper end of the win rate's 95% Wilson interval. `None` with no games.
    #[serde(default)]
    pub win_rate_upper_bound: Option<f64>,
    /// Estimated share of matches in which a player at or above the floor
    /// picked the god, from 0 to 1.
    #[serde(default)]
    pub pick_rate: Option<f64>,
}

/// A rank floor as a trends response names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct TrendRank {
    /// The rank's ID: `"obsidian"`, `"master"` or `"demigod"`, the values
    /// [`Rank::as_str`](crate::Rank::as_str) gives.
    pub id: String,
    /// The lowest SR that counts as this rank.
    pub min_sr: u32,
}

/// The order `GET /v1/stats/patches` returns gods in.
///
/// ```
/// assert_eq!(smitebrain_api::PatchTrendsOrder::MostPlayed.as_str(), "most-played");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PatchTrendsOrder {
    /// Largest [`win_rate_delta`](PatchTrend::win_rate_delta) first: the
    /// biggest gains. The API's default.
    Rise,
    /// Smallest [`win_rate_delta`](PatchTrend::win_rate_delta) first: the
    /// biggest drops.
    Fall,
    /// Most games on the current patch first.
    MostPlayed,
}

impl PatchTrendsOrder {
    /// The value the API uses for this order, such as `"most-played"`.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Rise => "rise",
            Self::Fall => "fall",
            Self::MostPlayed => "most-played",
        }
    }
}

/// Optional filters for
/// [`Client::patch_trends`](crate::Client::patch_trends).
///
/// Every field is optional. A field left as `None` is not sent, so the API's
/// own default applies. The endpoint always compares the previous patch
/// with the current one, so there is no window to choose.
///
/// ```
/// use smitebrain_api::{PatchTrendsOptions, PatchTrendsOrder, Role, RoleFilter};
///
/// let options = PatchTrendsOptions::new()
///     .role(Role::Jungle)
///     .order(PatchTrendsOrder::Fall)
///     .min_games(200)
///     .limit(10);
/// assert_eq!(options.role, Some(RoleFilter::Only(Role::Jungle)));
///
/// // One god, in its main role on both patches.
/// let thor = PatchTrendsOptions::new().god("Thor").role(RoleFilter::Main);
/// assert_eq!(thor.god.as_deref(), Some("Thor"));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct PatchTrendsOptions {
    /// Count only games played in this role, or in the god's main role. The
    /// API default is all roles. The API accepts
    /// [`RoleFilter::Main`] only together with [`god`](Self::god).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<RoleFilter>,
    /// Return only this god, by name, slug or ID, even when it has fewer
    /// games than the minimum. The API default is every god.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub god: Option<String>,
    /// Keep only gods with at least this many games on each of the two
    /// patches, from 0 to 100,000. The API default is 100. The API ignores
    /// it when [`god`](Self::god) is set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_games: Option<u32>,
    /// Return at most this many gods, from 1 to 500. The API default is
    /// every god.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// The order of the gods. The API default is the biggest win-rate gains
    /// first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<PatchTrendsOrder>,
    /// Pin the request to this release ID, as read from the manifest, so
    /// that several requests return one consistent data set. Unpinned, the
    /// API answers from its current release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<String>,
}

impl PatchTrendsOptions {
    /// No filters: the API's defaults apply.
    pub fn new() -> Self {
        Self::default()
    }

    /// Count only games played in this role. Pass a [`Role`], or
    /// [`RoleFilter::Main`] together with [`god`](Self::god) for that god's
    /// main role.
    pub fn role(mut self, role: impl Into<RoleFilter>) -> Self {
        self.role = Some(role.into());
        self
    }

    /// Return only this god, by name, slug or ID.
    pub fn god(mut self, god: impl Into<String>) -> Self {
        self.god = Some(god.into());
        self
    }

    /// Keep only gods with at least this many games on each patch, from 0
    /// to 100,000.
    pub fn min_games(mut self, min_games: u32) -> Self {
        self.min_games = Some(min_games);
        self
    }

    /// Return at most this many gods, from 1 to 500.
    pub fn limit(mut self, limit: u32) -> Self {
        self.limit = Some(limit);
        self
    }

    /// Return the gods in this order.
    pub fn order(mut self, order: PatchTrendsOrder) -> Self {
        self.order = Some(order);
        self
    }

    /// Pin the request to this release ID, as read from the manifest.
    pub fn release(mut self, release: impl Into<String>) -> Self {
        self.release = Some(release.into());
        self
    }
}

/// How each god's results changed from the previous patch to the current
/// one, as returned by `GET /v1/stats/patches`.
///
/// A change is not a patch note: it can come from the patch, from who plays
/// the god, or from chance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct PatchTrends {
    /// One entry per god that passed the filters, in the requested order.
    /// Empty when the previous patch has no stats.
    pub gods: Vec<PatchTrend>,
    /// When these stats were computed, as an RFC 3339 timestamp.
    #[serde(default)]
    pub computed_at: Option<String>,
    /// The rank, role and two patch windows the API compared.
    #[serde(default)]
    pub scope: Option<PatchTrendsScope>,
    /// The whole cohort on the current patch.
    #[serde(default)]
    pub sample: Option<StatsSample>,
    /// The whole cohort on the previous patch. `None` when that patch has
    /// no stats.
    #[serde(default)]
    pub previous_sample: Option<StatsSample>,
    /// How many gods passed the filters and how many were returned.
    #[serde(default)]
    pub count: Option<RowCount>,
    /// Display names of the god IDs in this response, keyed by ID.
    #[serde(default)]
    pub names: BTreeMap<String, String>,
}

/// One god's results on the previous and the current patch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct PatchTrend {
    /// God ID, such as `"god_87"`.
    pub god: String,
    /// The god's record on the previous patch.
    pub previous: PatchTrendRecord,
    /// The god's record on the current patch.
    pub current: PatchTrendRecord,
    /// The current win rate minus the previous one, from -1 to 1. `None` if
    /// either patch has no games.
    #[serde(default)]
    pub win_rate_delta: Option<f64>,
    /// The current pick rate minus the previous one, from -1 to 1. `None`
    /// if either patch has no games.
    #[serde(default)]
    pub pick_rate_delta: Option<f64>,
}

/// One god's record on one patch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct PatchTrendRecord {
    /// The patch's ID, such as `"ob50"`.
    pub patch: String,
    /// Player-games that pass the filters.
    pub games: u64,
    /// How many of those games were won.
    pub wins: u64,
    /// Wins divided by games, from 0 to 1. `None` with no games.
    #[serde(default)]
    pub win_rate: Option<f64>,
    /// Lower end of the win rate's 95% Wilson interval. `None` with no games.
    #[serde(default)]
    pub win_rate_lower_bound: Option<f64>,
    /// Upper end of the win rate's 95% Wilson interval. `None` with no games.
    #[serde(default)]
    pub win_rate_upper_bound: Option<f64>,
    /// Estimated share of matches in which a qualifying player picked the
    /// god, from 0 to 1.
    #[serde(default)]
    pub pick_rate: Option<f64>,
}

/// What a patch trends response covers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct PatchTrendsScope {
    /// The rank floor.
    pub rank: TrendRank,
    /// The role counted, or `None` for all roles. After a request for the
    /// god's main role, this is the role that resolved to.
    #[serde(default)]
    pub role: Option<Role>,
    /// The current patch's window.
    pub window: TrendWindow,
    /// The previous patch's window. `None` when that patch has no stats.
    #[serde(default)]
    pub previous_window: Option<TrendWindow>,
}

/// The part of `meta` that `GET /v1/stats/ranks` adds to the release.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RankTrendsMeta {
    #[serde(default)]
    computed_at: Option<String>,
    #[serde(default)]
    scope: Option<RankTrendsScope>,
    #[serde(default)]
    sample: Option<RankTrendSamples>,
    #[serde(default)]
    count: Option<RowCount>,
    #[serde(default)]
    names: BTreeMap<String, String>,
}

impl RankTrendsMeta {
    pub(crate) fn into_trends(self, gods: Vec<RankTrend>) -> RankTrends {
        RankTrends {
            gods,
            computed_at: self.computed_at,
            scope: self.scope,
            samples: self.sample,
            count: self.count,
            names: self.names,
        }
    }
}

/// The part of `meta` that `GET /v1/stats/patches` adds to the release.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PatchTrendsMeta {
    #[serde(default)]
    computed_at: Option<String>,
    #[serde(default)]
    scope: Option<PatchTrendsScope>,
    #[serde(default)]
    sample: Option<StatsSample>,
    #[serde(default)]
    previous_sample: Option<StatsSample>,
    #[serde(default)]
    count: Option<RowCount>,
    #[serde(default)]
    names: BTreeMap<String, String>,
}

impl PatchTrendsMeta {
    pub(crate) fn into_trends(self, gods: Vec<PatchTrend>) -> PatchTrends {
        PatchTrends {
            gods,
            computed_at: self.computed_at,
            scope: self.scope,
            sample: self.sample,
            previous_sample: self.previous_sample,
            count: self.count,
            names: self.names,
        }
    }
}
