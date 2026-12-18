//! Aspect stats: each aspect's results next to the same god's results
//! without it, as returned by `GET /v1/stats/aspects`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{RoleFilter, RowCount, StatsSample, StatsWindow};

/// The order `GET /v1/stats/aspects` lists aspects in.
///
/// ```
/// assert_eq!(smitebrain_api::AspectStatsOrder::MostUsed.as_str(), "most-used");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum AspectStatsOrder {
    /// Highest use rate first. The API's default.
    MostUsed,
    /// The aspects that gain the most over the god's no-aspect win rate
    /// first. Both sides of the comparison need at least 50 games unless
    /// [`AspectStatsOptions::min_games`] says otherwise.
    Best,
    /// The aspects that lose the most against the god's no-aspect win rate
    /// first, with the same games threshold as [`Best`](Self::Best).
    Worst,
}

impl AspectStatsOrder {
    /// The value the API uses for this order, such as `"most-used"`.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::MostUsed => "most-used",
            Self::Best => "best",
            Self::Worst => "worst",
        }
    }
}

/// Optional filters for [`Client::aspect_stats`](crate::Client::aspect_stats).
///
/// Every field is optional. A field left as `None` is not sent, so the API's
/// own default applies.
///
/// ```
/// use smitebrain_api::{AspectStatsOptions, AspectStatsOrder, Role, StatsWindow};
///
/// let options = AspectStatsOptions::new()
///     .role(Role::Jungle)
///     .window(StatsWindow::Days30)
///     .order(AspectStatsOrder::Best)
///     .min_games(20)
///     .limit(10);
/// assert_eq!(options.order, Some(AspectStatsOrder::Best));
/// assert_eq!(options.god, None);
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct AspectStatsOptions {
    /// Count only games played in this role. The API default is all roles.
    /// [`RoleFilter::Main`] means the main role of one god, so the API
    /// accepts it only together with `god`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<RoleFilter>,
    /// The time window. The API default is the current patch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<StatsWindow>,
    /// Return only this god's aspect: a god ID, slug or name. The API
    /// default is every god.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub god: Option<String>,
    /// The order of the list. The API default is most used first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<AspectStatsOrder>,
    /// Keep only aspects with at least this many games, from 0 to 100,000.
    /// For the orders [`Best`](AspectStatsOrder::Best) and
    /// [`Worst`](AspectStatsOrder::Worst) the no-aspect side needs as many
    /// too. The API default is 0 for most used and 50 for best and worst;
    /// [`AspectStatsList::min_games`] reports the threshold it used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_games: Option<u32>,
    /// Return at most this many aspects, from 1 to 500. The API default is
    /// every aspect.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// Pin the request to this release ID, as read from the manifest, so
    /// that several requests return one consistent data set. Unpinned, the
    /// API answers from its current release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<String>,
}

impl AspectStatsOptions {
    /// No filters: the API's defaults apply.
    pub fn new() -> Self {
        Self::default()
    }

    /// Count only games played in this role. Pass a [`Role`](crate::Role),
    /// or [`RoleFilter::Main`] together with [`god`](Self::god) for that
    /// god's most played role.
    pub fn role(mut self, role: impl Into<RoleFilter>) -> Self {
        self.role = Some(role.into());
        self
    }

    /// Use this time window.
    pub fn window(mut self, window: StatsWindow) -> Self {
        self.window = Some(window);
        self
    }

    /// Return only this god's aspect. Pass a god ID, slug or name.
    pub fn god(mut self, god: impl Into<String>) -> Self {
        self.god = Some(god.into());
        self
    }

    /// List the aspects in this order.
    pub fn order(mut self, order: AspectStatsOrder) -> Self {
        self.order = Some(order);
        self
    }

    /// Keep only aspects with at least this many games, from 0 to 100,000.
    pub fn min_games(mut self, min_games: u32) -> Self {
        self.min_games = Some(min_games);
        self
    }

    /// Return at most this many aspects, from 1 to 500.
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

/// Aspect stats for one ranked Conquest cohort, as returned by
/// `GET /v1/stats/aspects`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct AspectStatsList {
    /// One entry per aspect with games in scope, in the requested order.
    pub aspects: Vec<AspectStats>,
    /// When these stats were computed, as an RFC 3339 timestamp.
    #[serde(default)]
    pub computed_at: Option<String>,
    /// The whole cohort the aspects are drawn from.
    #[serde(default)]
    pub sample: Option<StatsSample>,
    /// How many aspects passed the filters and how many were returned.
    #[serde(default)]
    pub count: Option<RowCount>,
    /// The games threshold the API applied: the one asked for, or its
    /// default for the order.
    #[serde(default)]
    pub min_games: Option<u32>,
    /// Display names of the aspect and god IDs in this response, keyed by
    /// ID.
    #[serde(default)]
    pub names: BTreeMap<String, String>,
}

/// How a god performs with an aspect, next to how the same god performs in
/// games with confirmed no aspect.
///
/// `GET /v1/stats/aspects` lists these rows, and
/// [`ItemUsageStats::aspects`](crate::ItemUsageStats::aspects) holds them
/// for one aspect.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct AspectStats {
    /// Aspect ID, such as `"aspect_27"`.
    pub aspect: String,
    /// God ID of the god the aspect belongs to, such as `"god_18"`.
    pub god: String,
    /// Player-games with the aspect that pass the filters.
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
    /// Share of the god's games played with the aspect, from 0 to 1.
    #[serde(default)]
    pub use_rate: Option<f64>,
    /// The same god's results in games played with confirmed no aspect.
    pub without_aspect: NoAspectStats,
    /// The win rate with the aspect minus the win rate without it, from -1
    /// to 1: positive when the aspect does better. `None` if either side has
    /// no games.
    #[serde(default)]
    pub delta: Option<f64>,
    /// The line of the aspect's text that matched an effect filter. The API
    /// sends it only for such a filter, which no endpoint that returns this
    /// row offers yet, so expect `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub excerpt: Option<String>,
}

/// A god's results in games played with confirmed no aspect: the baseline an
/// [`AspectStats`] row is compared with.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct NoAspectStats {
    /// Player-games without an aspect that pass the filters.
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

/// The part of `meta` that `GET /v1/stats/aspects` adds to the release.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AspectStatsMeta {
    #[serde(default)]
    computed_at: Option<String>,
    #[serde(default)]
    sample: Option<StatsSample>,
    #[serde(default)]
    count: Option<RowCount>,
    #[serde(default)]
    scope: Option<AspectScope>,
    #[serde(default)]
    names: BTreeMap<String, String>,
}

/// The part of `meta.scope` this crate reads.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AspectScope {
    #[serde(default)]
    min_games: Option<u32>,
}

impl AspectStatsMeta {
    pub(crate) fn into_list(self, aspects: Vec<AspectStats>) -> AspectStatsList {
        AspectStatsList {
            aspects,
            computed_at: self.computed_at,
            sample: self.sample,
            count: self.count,
            min_games: self.scope.and_then(|scope| scope.min_games),
            names: self.names,
        }
    }
}
