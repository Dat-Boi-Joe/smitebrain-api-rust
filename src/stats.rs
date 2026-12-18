use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{Role, StatsWindow};

/// The field `GET /v1/stats/gods` sorts by, always descending.
///
/// ```
/// assert_eq!(
///     smitebrain_api::GodStatsSort::WinRateLowerBound.as_str(),
///     "winRateLowerBound"
/// );
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum GodStatsSort {
    /// Most games first. The API's default.
    Games,
    /// Highest win rate first.
    WinRate,
    /// Highest lower bound of the win rate's 95% Wilson interval first. It
    /// discounts small samples, which makes it the sort for a tier list.
    WinRateLowerBound,
    /// Highest pick rate first.
    PickRate,
}

impl GodStatsSort {
    /// The value the API uses for this sort, such as `"winRateLowerBound"`.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Games => "games",
            Self::WinRate => "winRate",
            Self::WinRateLowerBound => "winRateLowerBound",
            Self::PickRate => "pickRate",
        }
    }
}

/// Optional filters for [`Client::god_stats`](crate::Client::god_stats).
///
/// Every field is optional. A field left as `None` is not sent, so the API's
/// own default applies.
///
/// ```
/// use smitebrain_api::{GodStatsOptions, GodStatsSort, Role, StatsWindow};
///
/// let options = GodStatsOptions::new()
///     .role(Role::Jungle)
///     .window(StatsWindow::Days30)
///     .sort(GodStatsSort::WinRateLowerBound)
///     .min_games(50)
///     .limit(10);
/// assert_eq!(options.limit, Some(10));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct GodStatsOptions {
    /// Count only games played in this role. The API default is all roles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<Role>,
    /// The time window. The API default is the current patch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<StatsWindow>,
    /// The field to sort by, descending. The API default is games.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort: Option<GodStatsSort>,
    /// Keep only gods with at least this many games, from 0 to 100,000. The
    /// API default is 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_games: Option<u32>,
    /// Return at most this many gods, from 1 to 500. The API default is
    /// every god.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// Pin the request to this release ID, as read from the manifest, so
    /// that several requests return one consistent data set. Unpinned, the
    /// API answers from its current release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<String>,
}

impl GodStatsOptions {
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

    /// Sort by this field, descending.
    pub fn sort(mut self, sort: GodStatsSort) -> Self {
        self.sort = Some(sort);
        self
    }

    /// Keep only gods with at least this many games, from 0 to 100,000.
    pub fn min_games(mut self, min_games: u32) -> Self {
        self.min_games = Some(min_games);
        self
    }

    /// Return at most this many gods, from 1 to 500.
    pub fn limit(mut self, limit: u32) -> Self {
        self.limit = Some(limit);
        self
    }

    /// Pin the request to this release ID, as read from the manifest.
    pub fn release(mut self, release: impl Into<String>) -> Self {
        self.release = Some(release.into());
        self
    }
}

/// God stats for one ranked Conquest cohort, as returned by
/// `GET /v1/stats/gods`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct GodStatsList {
    /// One entry per god with games in scope, in the requested sort order.
    pub gods: Vec<GodStats>,
    /// When these stats were computed, as an RFC 3339 timestamp.
    #[serde(default)]
    pub computed_at: Option<String>,
    /// The whole cohort the gods are drawn from.
    #[serde(default)]
    pub sample: Option<StatsSample>,
    /// How many gods passed the filters and how many were returned.
    #[serde(default)]
    pub count: Option<RowCount>,
    /// Display names of the god IDs in this response, keyed by ID.
    #[serde(default)]
    pub names: BTreeMap<String, String>,
}

/// How one god performs in a stats cohort.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct GodStats {
    /// God ID, such as `"god_87"`.
    pub god: String,
    /// Player-games that pass the filters.
    pub games: u64,
    /// How many of those games were won.
    pub wins: u64,
    /// Wins divided by games, from 0 to 1. `None` with no games.
    #[serde(default)]
    pub win_rate: Option<f64>,
    /// Lower end of the win rate's 95% Wilson interval. It discounts small
    /// samples, so rank a tier list by it. `None` with no games.
    #[serde(default)]
    pub win_rate_lower_bound: Option<f64>,
    /// Upper end of the win rate's 95% Wilson interval. `None` with no games.
    #[serde(default)]
    pub win_rate_upper_bound: Option<f64>,
    /// Estimated share of matches in which a qualifying player picked the
    /// god, from 0 to 1.
    #[serde(default)]
    pub pick_rate: Option<f64>,
    /// The god's results in each role it was played in, most played first.
    /// The role filter does not narrow this list.
    #[serde(default)]
    pub roles: Vec<GodRoleStats>,
    /// Per-game averages.
    #[serde(default)]
    pub averages: StatAverages,
}

/// A god's results in one role.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct GodRoleStats {
    /// The role.
    pub role: Role,
    /// Player-games in this role.
    pub games: u64,
    /// How many of those games were won.
    pub wins: u64,
    /// Wins divided by games, from 0 to 1. `None` with no games.
    #[serde(default)]
    pub win_rate: Option<f64>,
    /// Lower end of the win rate's 95% Wilson interval.
    #[serde(default)]
    pub win_rate_lower_bound: Option<f64>,
    /// Upper end of the win rate's 95% Wilson interval.
    #[serde(default)]
    pub win_rate_upper_bound: Option<f64>,
    /// This role's share of the god's games with a known role, from 0 to 1.
    #[serde(default)]
    pub share: Option<f64>,
}

/// Averages per player-game that reports the metric. A `None` field means no
/// game reported it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct StatAverages {
    /// Kills.
    #[serde(default)]
    pub kills: Option<f64>,
    /// Deaths.
    #[serde(default)]
    pub deaths: Option<f64>,
    /// Assists.
    #[serde(default)]
    pub assists: Option<f64>,
    /// Damage dealt to players.
    #[serde(default)]
    pub damage: Option<f64>,
    /// Damage mitigated.
    #[serde(default)]
    pub damage_mitigated: Option<f64>,
    /// Damage taken.
    #[serde(default)]
    pub damage_taken: Option<f64>,
}

/// The size and overall result of a stats cohort.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct StatsSample {
    /// Matches with at least one qualifying player.
    pub matches: u64,
    /// Qualifying player-games.
    pub games: u64,
    /// How many of those games were won.
    pub wins: u64,
    /// The cohort's win rate, from 0 to 1. It tends to sit above one half,
    /// because players at or above the rank floor also beat players below it.
    #[serde(default)]
    pub win_rate: Option<f64>,
    /// Estimated qualifying players per match. Pick rates are scaled by it.
    pub players_per_match: f64,
}

/// How many rows a list matched and how many it returned.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct RowCount {
    /// Rows that passed the filters, before the limit.
    pub matched: u64,
    /// Rows returned, after the limit.
    pub returned: u64,
}

/// The part of `meta` that `GET /v1/stats/gods` adds to the release.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GodStatsMeta {
    #[serde(default)]
    computed_at: Option<String>,
    #[serde(default)]
    sample: Option<StatsSample>,
    #[serde(default)]
    count: Option<RowCount>,
    #[serde(default)]
    names: BTreeMap<String, String>,
}

impl GodStatsMeta {
    pub(crate) fn into_list(self, gods: Vec<GodStats>) -> GodStatsList {
        GodStatsList {
            gods,
            computed_at: self.computed_at,
            sample: self.sample,
            count: self.count,
            names: self.names,
        }
    }
}
