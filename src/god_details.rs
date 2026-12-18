//! Detailed stats for a god: its totals plus aspect, item and matchup lists.
//! `GET /v1/stats/gods/{god}` returns them for one god and
//! `GET /v1/stats/god-details` for every god at once.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{GodStats, Role, RowCount, StatsSample, StatsWindow};

/// Which role's games to count for one god: a named role, or whichever role
/// the god is played in most.
///
/// A [`Role`] converts into it, so setters that take a role filter accept a
/// plain role too.
///
/// ```
/// use smitebrain_api::{Role, RoleFilter};
///
/// assert_eq!(RoleFilter::Main.as_str(), "main");
/// assert_eq!(RoleFilter::from(Role::Jungle).as_str(), "jungle");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RoleFilter {
    /// The god's main role: the one it was played in most at Obsidian and
    /// above over the last 30 days. If no main role is recorded, the API
    /// answers for all roles.
    Main,
    /// Only games played in this role.
    #[serde(untagged)]
    Only(Role),
}

impl RoleFilter {
    /// The value the API uses for this filter, such as `"main"` or
    /// `"jungle"`.
    pub fn as_str(&self) -> &str {
        match self {
            Self::Main => "main",
            Self::Only(role) => role.as_str(),
        }
    }
}

impl From<Role> for RoleFilter {
    fn from(role: Role) -> Self {
        Self::Only(role)
    }
}

/// Optional filters for
/// [`Client::god_stats_detail`](crate::Client::god_stats_detail).
///
/// Every field is optional. A field left as `None` is not sent, so the API's
/// own default applies.
///
/// ```
/// use smitebrain_api::{GodStatsDetailOptions, RoleFilter, StatsWindow};
///
/// let options = GodStatsDetailOptions::new()
///     .role(RoleFilter::Main)
///     .window(StatsWindow::Days30)
///     .min_games(20)
///     .limit(50)
///     .include_components(true);
/// assert_eq!(options.limit, Some(50));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct GodStatsDetailOptions {
    /// Count only games played in this role, or in the god's main role. The
    /// API default is all roles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<RoleFilter>,
    /// The time window. The API default is the current patch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<StatsWindow>,
    /// Keep only rows with at least this many games in the aspect, item and
    /// matchup lists, from 0 to 100,000. The API default is 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_games: Option<u32>,
    /// Return at most this many rows in each aspect, item and matchup list,
    /// from 1 to 500. The API default is 10.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// Whether the core item list includes items below tier 3, which are
    /// components of finished items. The API default is `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_components: Option<bool>,
    /// Pin the request to this release ID, as read from the manifest, so
    /// that several requests return one consistent data set. Unpinned, the
    /// API answers from its current release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<String>,
}

impl GodStatsDetailOptions {
    /// No filters: the API's defaults apply.
    pub fn new() -> Self {
        Self::default()
    }

    /// Count only games played in this role. Pass a [`Role`], or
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

    /// Keep only list rows with at least this many games, from 0 to 100,000.
    pub fn min_games(mut self, min_games: u32) -> Self {
        self.min_games = Some(min_games);
        self
    }

    /// Return at most this many rows in each list, from 1 to 500.
    pub fn limit(mut self, limit: u32) -> Self {
        self.limit = Some(limit);
        self
    }

    /// Include core items below tier 3 (`true`) or leave them out (`false`).
    pub fn include_components(mut self, include_components: bool) -> Self {
        self.include_components = Some(include_components);
        self
    }

    /// Pin the request to this release ID, as read from the manifest.
    pub fn release(mut self, release: impl Into<String>) -> Self {
        self.release = Some(release.into());
        self
    }
}

/// Optional filters for
/// [`Client::bulk_god_details`](crate::Client::bulk_god_details).
///
/// Every field is optional. A field left as `None` is not sent, so the API's
/// own default applies.
///
/// ```
/// use smitebrain_api::{BulkGodDetailsOptions, Role, StatsWindow};
///
/// let options = BulkGodDetailsOptions::new()
///     .role(Role::Support)
///     .window(StatsWindow::Patch("ob50".to_owned()))
///     .release("r1797556484-e85ff0bde96f4bb4");
/// assert_eq!(options.role, Some(Role::Support));
/// assert_eq!(options.limit, None);
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct BulkGodDetailsOptions {
    /// Count only games played in this role. The API default is all roles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<Role>,
    /// The time window. The API default is the current patch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<StatsWindow>,
    /// Keep only rows with at least this many games in each god's aspect,
    /// item and matchup lists, from 0 to 100,000. It does not remove gods.
    /// The API default is 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_games: Option<u32>,
    /// Return at most this many rows in each aspect, item and matchup list
    /// of each god, from 1 to 500. It does not limit the number of gods.
    /// The API default is every row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// Pin the request to this release ID, as read from the manifest, so
    /// that several requests return one consistent data set. Unpinned, the
    /// API answers from its current release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<String>,
}

impl BulkGodDetailsOptions {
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

    /// Keep only list rows with at least this many games, from 0 to 100,000.
    pub fn min_games(mut self, min_games: u32) -> Self {
        self.min_games = Some(min_games);
        self
    }

    /// Return at most this many rows in each list of each god, from 1 to 500.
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

/// One god's detailed stats, as returned by `GET /v1/stats/gods/{god}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct GodStatsDetail {
    /// The god's totals and its aspect, item and matchup lists.
    pub god: GodDetail,
    /// When these stats were computed, as an RFC 3339 timestamp.
    #[serde(default)]
    pub computed_at: Option<String>,
    /// The whole cohort the god's games are drawn from.
    #[serde(default)]
    pub sample: Option<StatsSample>,
    /// For each list, how many rows passed the filters and how many were
    /// returned.
    #[serde(default)]
    pub count: Option<GodDetailCounts>,
    /// Display names of the god, item and aspect IDs in this response, keyed
    /// by ID.
    #[serde(default)]
    pub names: BTreeMap<String, String>,
}

/// Detailed stats for every god of one ranked Conquest cohort, as returned
/// by `GET /v1/stats/god-details`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct GodDetailsList {
    /// One entry per god with games in scope, most played first.
    pub gods: Vec<GodDetail>,
    /// When these stats were computed, as an RFC 3339 timestamp.
    #[serde(default)]
    pub computed_at: Option<String>,
    /// The whole cohort the gods are drawn from.
    #[serde(default)]
    pub sample: Option<StatsSample>,
    /// How many gods have games in scope and how many were returned.
    #[serde(default)]
    pub count: Option<RowCount>,
    /// Display names of the god, item and aspect IDs in this response, keyed
    /// by ID.
    #[serde(default)]
    pub names: BTreeMap<String, String>,
}

/// A god's totals with its aspect, item and matchup lists. Each list is
/// sorted by games, most first.
///
/// A known god without games in scope has zero counts, `None` rates and
/// empty lists.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct GodDetail {
    /// The god's ID, overall record, role breakdown and averages: the same
    /// row [`Client::god_stats`](crate::Client::god_stats) lists.
    #[serde(flatten)]
    pub totals: GodStats,
    /// Results with each aspect, and with confirmed no aspect.
    #[serde(default)]
    pub aspects: Vec<GodAspectStats>,
    /// Games in which the player's aspect choice is unknown. They are in no
    /// row of `aspects`.
    #[serde(default)]
    pub unknown_aspect_games: u64,
    /// Starter items. A starter and its upgrade share one row.
    #[serde(default)]
    pub starters: Vec<GodStarterStats>,
    /// Relics.
    #[serde(default)]
    pub relics: Vec<GodItemStats>,
    /// Curios.
    #[serde(default)]
    pub curios: Vec<GodItemStats>,
    /// Items held in the six main inventory slots at match end. Relic
    /// upgrades count as core items.
    ///
    /// For one god the API leaves out items below tier 3 unless
    /// [`GodStatsDetailOptions::include_components`] asks for them. The bulk
    /// details keep every tier.
    #[serde(default)]
    pub core: Vec<GodCoreItemStats>,
    /// Results against enemy gods, most played first. Each row's `delta` is
    /// measured against the win rate in `totals`.
    #[serde(default)]
    pub matchups: Vec<MatchupStats>,
}

/// A god's results with one aspect, or with confirmed no aspect.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct GodAspectStats {
    /// Aspect ID, such as `"aspect_27"`. `None` is the row for games played
    /// with confirmed no aspect.
    #[serde(default)]
    pub aspect: Option<String>,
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
    /// Share of the god's games played with this aspect, from 0 to 1.
    #[serde(default)]
    pub use_rate: Option<f64>,
}

/// A god's results with one starter item. The starter's upgrade is folded
/// into the same row, because an upgrade only shows up in longer games.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct GodStarterStats {
    /// Item ID of the base starter, such as `"item_153"`.
    pub item: String,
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
    /// Share of the god's games with this starter, from 0 to 1.
    #[serde(default)]
    pub use_rate: Option<f64>,
    /// Item ID of the upgraded starter, or `None` if it has no upgrade.
    #[serde(default)]
    pub upgrades_to: Option<String>,
    /// How many of the games ended holding the upgraded starter.
    #[serde(default)]
    pub upgraded_games: u64,
}

/// A god's results with one relic or curio.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct GodItemStats {
    /// Item ID, such as `"item_101"`.
    pub item: String,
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
    /// Share of the god's games with this item in the slot, from 0 to 1.
    #[serde(default)]
    pub use_rate: Option<f64>,
}

/// A god's results with one item in its main inventory.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct GodCoreItemStats {
    /// Item ID, such as `"item_110"`.
    pub item: String,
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
    /// Share of the god's games with this item in the main inventory, from
    /// 0 to 1.
    #[serde(default)]
    pub use_rate: Option<f64>,
    /// What the catalogue says the item is. The API calls this field `type`.
    #[serde(rename = "type")]
    pub kind: EquipmentType,
    /// Shop tier. Tier 3 items are finished; lower tiers are components.
    /// `None` means the shop assigns the item no tier.
    #[serde(default)]
    pub tier: Option<u32>,
}

/// The kind of equipment a catalogue entry is.
///
/// ```
/// assert_eq!(smitebrain_api::EquipmentType::GodItem.as_str(), "god-item");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum EquipmentType {
    /// An ordinary shop item.
    Item,
    /// A starter item.
    Starter,
    /// A relic.
    Relic,
    /// A curio.
    Curio,
    /// A consumable.
    Consumable,
    /// An item that belongs to one god.
    GodItem,
    /// An aspect.
    Aspect,
    /// A type this version of the crate does not know, as the API sent it.
    #[serde(untagged)]
    Unknown(String),
}

impl EquipmentType {
    /// The value the API uses for this type, such as `"god-item"`.
    pub fn as_str(&self) -> &str {
        match self {
            Self::Item => "item",
            Self::Starter => "starter",
            Self::Relic => "relic",
            Self::Curio => "curio",
            Self::Consumable => "consumable",
            Self::GodItem => "god-item",
            Self::Aspect => "aspect",
            Self::Unknown(kind) => kind,
        }
    }
}

/// A god's results against one enemy god.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct MatchupStats {
    /// God ID of the enemy, such as `"god_83"`.
    pub opponent: String,
    /// Player-games with that god on the enemy team, whatever the enemy's
    /// own rank or role.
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
    /// The matchup's win rate minus the god's own win rate in the same
    /// scope, from -1 to 1. `None` with no games.
    #[serde(default)]
    pub delta: Option<f64>,
    /// The enemy god's most played role at this rank and window, across all
    /// its games. `None` if no role is known.
    #[serde(default)]
    pub opponent_role: Option<Role>,
}

/// Row counts for each list of a [`GodDetail`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct GodDetailCounts {
    /// Rows of [`GodDetail::aspects`].
    pub aspects: RowCount,
    /// Rows of [`GodDetail::starters`].
    pub starters: RowCount,
    /// Rows of [`GodDetail::relics`].
    pub relics: RowCount,
    /// Rows of [`GodDetail::curios`].
    pub curios: RowCount,
    /// Rows of [`GodDetail::core`].
    pub core: RowCount,
    /// Rows of [`GodDetail::matchups`].
    pub matchups: RowCount,
}

/// The part of `meta` that `GET /v1/stats/gods/{god}` adds to the release.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GodStatsDetailMeta {
    #[serde(default)]
    computed_at: Option<String>,
    #[serde(default)]
    sample: Option<StatsSample>,
    #[serde(default)]
    count: Option<GodDetailCounts>,
    #[serde(default)]
    names: BTreeMap<String, String>,
}

impl GodStatsDetailMeta {
    pub(crate) fn into_detail(self, god: GodDetail) -> GodStatsDetail {
        GodStatsDetail {
            god,
            computed_at: self.computed_at,
            sample: self.sample,
            count: self.count,
            names: self.names,
        }
    }
}

/// The part of `meta` that `GET /v1/stats/god-details` adds to the release.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GodDetailsListMeta {
    #[serde(default)]
    computed_at: Option<String>,
    #[serde(default)]
    sample: Option<StatsSample>,
    #[serde(default)]
    count: Option<RowCount>,
    #[serde(default)]
    names: BTreeMap<String, String>,
}

impl GodDetailsListMeta {
    pub(crate) fn into_list(self, gods: Vec<GodDetail>) -> GodDetailsList {
        GodDetailsList {
            gods,
            computed_at: self.computed_at,
            sample: self.sample,
            count: self.count,
            names: self.names,
        }
    }
}
