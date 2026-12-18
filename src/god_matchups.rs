//! One god's matchups against enemy gods, measured against the god's own win
//! rate. `GET /v1/stats/gods/{god}/matchups` returns them.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{MatchupStats, Role, RoleFilter, RowCount, StatsSample, StatsWindow};

/// How `GET /v1/stats/gods/{god}/matchups` picks and orders its rows.
///
/// ```
/// use smitebrain_api::MatchupOrder;
///
/// assert_eq!(MatchupOrder::Worst.as_str(), "worst");
/// assert_eq!(MatchupOrder::MostPlayed.as_str(), "most-played");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum MatchupOrder {
    /// Only enemies the god does worse against than usual, with the lowest
    /// upper bound of the win rate's 95% Wilson interval first: the god's
    /// counters. The raw win rates need not be in order. The API's default.
    Worst,
    /// Only enemies the god does better against than usual, with the highest
    /// lower bound of the win rate's 95% Wilson interval first.
    Best,
    /// Every enemy, most games first.
    MostPlayed,
}

impl MatchupOrder {
    /// The value the API uses for this order, such as `"most-played"`.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Worst => "worst",
            Self::Best => "best",
            Self::MostPlayed => "most-played",
        }
    }
}

/// Optional filters for
/// [`Client::god_matchups`](crate::Client::god_matchups).
///
/// Every field is optional. A field left as `None` is not sent, so the API's
/// own default applies.
///
/// ```
/// use smitebrain_api::{GodMatchupsOptions, MatchupOrder, Role};
///
/// let options = GodMatchupsOptions::new()
///     .opponent_role(Role::Jungle)
///     .min_games(50)
///     .limit(10)
///     .order(MatchupOrder::Best);
/// assert_eq!(options.order, Some(MatchupOrder::Best));
/// assert_eq!(options.opponent, None);
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct GodMatchupsOptions {
    /// Count only games the god played in this role, or in its main role.
    /// The API default is all roles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<RoleFilter>,
    /// The time window. The API default is the last 30 days, not the current
    /// patch, because one patch gives few games per pair.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<StatsWindow>,
    /// An enemy god, by ID, slug or name, whose pair is returned even if it
    /// has fewer games than `min_games`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opponent: Option<String>,
    /// Keep only enemy gods whose most played role, at this rank and window,
    /// is this one. Each pair still counts every game against that god, in
    /// any role.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opponent_role: Option<Role>,
    /// Keep only pairs with at least this many games, from 0 to 100,000. The
    /// API default is 30.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_games: Option<u32>,
    /// Return at most this many matchups, from 1 to 500. The API default
    /// is 5.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// Which matchups to return and in what order. The API default is
    /// [`MatchupOrder::Worst`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<MatchupOrder>,
    /// Pin the request to this release ID, as read from the manifest, so
    /// that several requests return one consistent data set. Unpinned, the
    /// API answers from its current release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<String>,
}

impl GodMatchupsOptions {
    /// No filters: the API's defaults apply.
    pub fn new() -> Self {
        Self::default()
    }

    /// Count only games the god played in this role. Pass a [`Role`], or
    /// [`RoleFilter::Main`] for the god's most played role.
    pub fn role(mut self, role: impl Into<RoleFilter>) -> Self {
        self.role = Some(role.into());
        self
    }

    /// Use this time window.
    pub fn window(mut self, window: StatsWindow) -> Self {
        self.window = Some(window);
        self
    }

    /// Return the pair with this enemy god, given by ID, slug or name, even
    /// if it has fewer games than the minimum.
    pub fn opponent(mut self, opponent: impl Into<String>) -> Self {
        self.opponent = Some(opponent.into());
        self
    }

    /// Keep only enemy gods whose most played role is this one.
    pub fn opponent_role(mut self, opponent_role: Role) -> Self {
        self.opponent_role = Some(opponent_role);
        self
    }

    /// Keep only pairs with at least this many games, from 0 to 100,000.
    pub fn min_games(mut self, min_games: u32) -> Self {
        self.min_games = Some(min_games);
        self
    }

    /// Return at most this many matchups, from 1 to 500.
    pub fn limit(mut self, limit: u32) -> Self {
        self.limit = Some(limit);
        self
    }

    /// Return the worst matchups, the best ones, or the most played ones.
    pub fn order(mut self, order: MatchupOrder) -> Self {
        self.order = Some(order);
        self
    }

    /// Pin the request to this release ID, as read from the manifest.
    pub fn release(mut self, release: impl Into<String>) -> Self {
        self.release = Some(release.into());
        self
    }
}

/// One god's matchups, as returned by `GET /v1/stats/gods/{god}/matchups`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct GodMatchups {
    /// God ID of the god that answered, such as `"god_18"`.
    pub god: String,
    /// The god's own record in the same rank, role and window. Each
    /// matchup's `delta` is measured against its win rate.
    pub baseline: MatchupBaseline,
    /// The god's results against enemy gods, in the requested order.
    #[serde(default)]
    pub matchups: Vec<MatchupStats>,
    /// When these stats were computed, as an RFC 3339 timestamp.
    #[serde(default)]
    pub computed_at: Option<String>,
    /// The whole cohort the god's games are drawn from.
    #[serde(default)]
    pub sample: Option<StatsSample>,
    /// How many matchups passed the filters and how many were returned.
    #[serde(default)]
    pub count: Option<RowCount>,
    /// Display names of the god IDs in this response, keyed by ID.
    #[serde(default)]
    pub names: BTreeMap<String, String>,
}

/// A god's overall record in the scope its matchups are measured in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct MatchupBaseline {
    /// The god's player-games in scope, against any enemy.
    pub games: u64,
    /// How many of those games were won.
    pub wins: u64,
    /// Wins divided by games, from 0 to 1. `None` with no games.
    #[serde(default)]
    pub win_rate: Option<f64>,
}

/// The `data` of `GET /v1/stats/gods/{god}/matchups`.
#[derive(Deserialize)]
pub(crate) struct GodMatchupsData {
    god: String,
    baseline: MatchupBaseline,
    #[serde(default)]
    matchups: Vec<MatchupStats>,
}

/// The part of `meta` that `GET /v1/stats/gods/{god}/matchups` adds to the
/// release.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GodMatchupsMeta {
    #[serde(default)]
    computed_at: Option<String>,
    #[serde(default)]
    sample: Option<StatsSample>,
    #[serde(default)]
    count: Option<RowCount>,
    #[serde(default)]
    names: BTreeMap<String, String>,
}

impl GodMatchupsMeta {
    pub(crate) fn into_matchups(self, data: GodMatchupsData) -> GodMatchups {
        GodMatchups {
            god: data.god,
            baseline: data.baseline,
            matchups: data.matchups,
            computed_at: self.computed_at,
            sample: self.sample,
            count: self.count,
            names: self.names,
        }
    }
}
