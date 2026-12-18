//! Item stats: `GET /v1/stats/items` lists how items perform in each
//! equipment slot, and `GET /v1/stats/items/{item}` returns one item's place
//! in its slots and the gods that hold it most.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{ItemType, RequestedItem, Role, RowCount, StatsSample, StatsWindow};

/// The field `GET /v1/stats/items` sorts by, always descending.
///
/// ```
/// assert_eq!(smitebrain_api::ItemStatsSort::UseRate.as_str(), "useRate");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ItemStatsSort {
    /// Highest use rate first. The API's default.
    UseRate,
    /// Highest lower bound of the win rate's 95% Wilson interval first. It
    /// discounts small samples.
    WinRateLowerBound,
    /// Highest win rate first.
    WinRate,
    /// Most games first.
    Games,
}

impl ItemStatsSort {
    /// The value the API uses for this sort, such as `"useRate"`.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::UseRate => "useRate",
            Self::WinRateLowerBound => "winRateLowerBound",
            Self::WinRate => "winRate",
            Self::Games => "games",
        }
    }
}

/// The equipment slot `GET /v1/stats/items` can be narrowed to.
///
/// Responses name slots with [`ItemSlot`], which converts into this filter
/// unless it is a slot this version of the crate does not know.
///
/// ```
/// use smitebrain_api::{ItemSlot, ItemSlotFilter};
///
/// assert_eq!(ItemSlotFilter::Core.as_str(), "core");
/// assert_eq!(ItemSlotFilter::Unrecorded.as_str(), "unknown");
/// assert_eq!(ItemSlotFilter::try_from(ItemSlot::Relic), Ok(ItemSlotFilter::Relic));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemSlotFilter {
    /// The starter slot.
    Starter,
    /// The relic slot.
    Relic,
    /// The curio (ward) slot.
    Curio,
    /// The six main inventory slots.
    Core,
    /// Items whose slot was not recorded (`"unknown"` in the API).
    #[serde(rename = "unknown")]
    Unrecorded,
}

impl ItemSlotFilter {
    /// The value the API uses for this slot, such as `"core"`.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Starter => "starter",
            Self::Relic => "relic",
            Self::Curio => "curio",
            Self::Core => "core",
            Self::Unrecorded => "unknown",
        }
    }
}

impl TryFrom<ItemSlot> for ItemSlotFilter {
    type Error = ItemSlot;

    /// Fails with the slot itself if it is [`ItemSlot::Unknown`], which the
    /// API would reject as a filter.
    fn try_from(slot: ItemSlot) -> Result<Self, Self::Error> {
        match slot {
            ItemSlot::Starter => Ok(Self::Starter),
            ItemSlot::Relic => Ok(Self::Relic),
            ItemSlot::Curio => Ok(Self::Curio),
            ItemSlot::Core => Ok(Self::Core),
            ItemSlot::Unrecorded => Ok(Self::Unrecorded),
            ItemSlot::Unknown(_) => Err(slot),
        }
    }
}

/// The equipment slot an item was held in, as item stats report it.
///
/// ```
/// assert_eq!(smitebrain_api::ItemSlot::Core.as_str(), "core");
/// assert_eq!(smitebrain_api::ItemSlot::Unrecorded.as_str(), "unknown");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum ItemSlot {
    /// The starter slot.
    Starter,
    /// The relic slot.
    Relic,
    /// The curio (ward) slot.
    Curio,
    /// The six main inventory slots.
    Core,
    /// The match data did not record which slot held the item. The API
    /// calls this slot `"unknown"`.
    #[serde(rename = "unknown")]
    Unrecorded,
    /// A slot this version of the crate does not know, as the API sent it.
    #[serde(untagged)]
    Unknown(String),
}

impl ItemSlot {
    /// The value the API uses for this slot, such as `"core"`.
    pub fn as_str(&self) -> &str {
        match self {
            Self::Starter => "starter",
            Self::Relic => "relic",
            Self::Curio => "curio",
            Self::Core => "core",
            Self::Unrecorded => "unknown",
            Self::Unknown(slot) => slot,
        }
    }
}

/// Optional filters for [`Client::item_stats`](crate::Client::item_stats).
///
/// Every field is optional. A field left as `None` is not sent, so the API's
/// own default applies.
///
/// ```
/// use smitebrain_api::{ItemSlotFilter, ItemStatsOptions, ItemStatsSort, Role, StatsWindow};
///
/// let options = ItemStatsOptions::new()
///     .role(Role::Carry)
///     .window(StatsWindow::Days30)
///     .slot(ItemSlotFilter::Core)
///     .effect("anti heal")
///     .sort(ItemStatsSort::WinRateLowerBound)
///     .min_games(100)
///     .limit(20);
/// assert_eq!(options.effect.as_deref(), Some("anti heal"));
/// assert_eq!(options.include_components, None);
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ItemStatsOptions {
    /// Count only games played in this role. The API default is all roles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<Role>,
    /// The time window. The API default is the current patch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<StatsWindow>,
    /// The field to sort by, descending. The API default is use rate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort: Option<ItemStatsSort>,
    /// Keep only this equipment slot. The API default is every item slot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<ItemSlotFilter>,
    /// Keep only items whose text matches these words, or a short form such
    /// as `"cdr"`, `"anti heal"`, `"crit"` or `"stun"`; 1 to 128 characters.
    /// Matching is by words, so `"slow"` also finds slow immunity. Each
    /// matching row then carries an [`excerpt`](ItemSlotStats::excerpt).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect: Option<String>,
    /// Keep only rows with at least this many games, from 0 to 100,000. The
    /// API default is 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_games: Option<u32>,
    /// Return at most this many rows, from 1 to 500. The API default is
    /// every row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// Whether the core slot includes items below tier 3, which are
    /// components of finished items. The API default is `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_components: Option<bool>,
    /// Pin the request to this release ID, as read from the manifest, so
    /// that several requests return one consistent data set. Unpinned, the
    /// API answers from its current release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<String>,
}

impl ItemStatsOptions {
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
    pub fn sort(mut self, sort: ItemStatsSort) -> Self {
        self.sort = Some(sort);
        self
    }

    /// Keep only this equipment slot.
    pub fn slot(mut self, slot: ItemSlotFilter) -> Self {
        self.slot = Some(slot);
        self
    }

    /// Keep only items whose text matches these words or short form, such
    /// as `"anti heal"`; 1 to 128 characters.
    pub fn effect(mut self, effect: impl Into<String>) -> Self {
        self.effect = Some(effect.into());
        self
    }

    /// Keep only rows with at least this many games, from 0 to 100,000.
    pub fn min_games(mut self, min_games: u32) -> Self {
        self.min_games = Some(min_games);
        self
    }

    /// Return at most this many rows, from 1 to 500.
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
/// [`Client::item_stats_detail`](crate::Client::item_stats_detail).
///
/// Every field is optional. A field left as `None` is not sent, so the API's
/// own default applies.
///
/// ```
/// use smitebrain_api::{ItemStatsDetailOptions, Role, StatsWindow};
///
/// let options = ItemStatsDetailOptions::new()
///     .role(Role::Jungle)
///     .window(StatsWindow::Days30);
/// assert_eq!(options.role, Some(Role::Jungle));
/// assert_eq!(options.release, None);
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ItemStatsDetailOptions {
    /// Count only games played in this role. The API default is all roles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<Role>,
    /// The time window. The API default is the current patch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<StatsWindow>,
    /// Pin the request to this release ID, as read from the manifest, so
    /// that several requests return one consistent data set. Unpinned, the
    /// API answers from its current release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<String>,
}

impl ItemStatsDetailOptions {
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

    /// Pin the request to this release ID, as read from the manifest.
    pub fn release(mut self, release: impl Into<String>) -> Self {
        self.release = Some(release.into());
        self
    }
}

/// Item stats for one ranked Conquest cohort, as returned by
/// `GET /v1/stats/items`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ItemStatsList {
    /// One row per item and slot with games in scope, in the requested sort
    /// order. An item held in more than one slot has a row for each.
    pub items: Vec<ItemSlotStats>,
    /// When these stats were computed, as an RFC 3339 timestamp.
    #[serde(default)]
    pub computed_at: Option<String>,
    /// The whole cohort the rows are drawn from.
    #[serde(default)]
    pub sample: Option<StatsSample>,
    /// How many rows passed the filters and how many were returned.
    #[serde(default)]
    pub count: Option<RowCount>,
    /// Display names of the item IDs in this response, keyed by ID.
    #[serde(default)]
    pub names: BTreeMap<String, String>,
}

/// How one item performs in one equipment slot.
///
/// Item win rates favour long, won games, so compare items within a slot
/// rather than across slots.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ItemSlotStats {
    /// Item ID, such as `"item_32"`. In the starter slot this is the base
    /// starter: a starter and its upgrade share one row.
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
    /// Share of all player-games in scope with this item in this slot, from
    /// 0 to 1.
    #[serde(default)]
    pub use_rate: Option<f64>,
    /// What the catalogue says the item is. The API calls this field `type`.
    #[serde(rename = "type")]
    pub kind: ItemType,
    /// Shop tier. Tier 3 items are finished; lower tiers are components.
    /// `None` means the shop assigns the item no tier.
    #[serde(default)]
    pub tier: Option<u32>,
    /// The slot the item was held in.
    pub slot: ItemSlot,
    /// Item ID of the upgraded starter. `None` for a starter without an
    /// upgrade, and outside the starter slot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upgrades_to: Option<String>,
    /// How many of the games ended holding the upgraded starter. `None`
    /// outside the starter slot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upgraded_games: Option<u64>,
    /// The line of the item's text that matched the effect filter. `None`
    /// when the request had no [`effect`](ItemStatsOptions::effect).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub excerpt: Option<String>,
}

/// One item's stats, as returned by `GET /v1/stats/items/{item}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ItemStatsDetail {
    /// The item's record in each slot and the gods that hold it most.
    pub item: ItemUsageStats,
    /// When these stats were computed, as an RFC 3339 timestamp.
    #[serde(default)]
    pub computed_at: Option<String>,
    /// The whole cohort the item's games are drawn from.
    #[serde(default)]
    pub sample: Option<StatsSample>,
    /// Display names of the item, aspect and god IDs in this response,
    /// keyed by ID.
    #[serde(default)]
    pub names: BTreeMap<String, String>,
    /// What the request asked for and what it matched. Present only when
    /// the item was found by a partial name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requested: Option<RequestedItem>,
}

/// Where one item stands in the slots it is held in, and who holds it.
///
/// An ordinary item fills [`slots`](Self::slots). An aspect is not held in
/// a slot: it fills [`aspects`](Self::aspects) instead, and
/// [`kind`](Self::kind) says which of the two this is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ItemUsageStats {
    /// Item ID, such as `"item_148"`, or aspect ID, such as `"aspect_54"`.
    /// For a starter upgrade this is its base starter, whose row the
    /// upgrade shares.
    pub item: String,
    /// Whether these are an item's slot stats or an aspect's comparison.
    pub kind: ItemStatsKind,
    /// The catalogue's one-line description of the item, if it has one.
    #[serde(default)]
    pub summary: Option<String>,
    /// Item ID the request named, when it differs from
    /// [`item`](Self::item): a starter upgrade, answered with its base
    /// starter's stats.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requested: Option<String>,
    /// The item's own record in each slot it is held in, with its place
    /// among that slot's items. Read the item's win rate from here. Empty
    /// for an aspect.
    #[serde(default)]
    pub slots: Vec<ItemSlotRank>,
    /// For an aspect: one row per god that played it, next to the same
    /// god's games without an aspect. Empty for an ordinary item.
    #[serde(default)]
    pub aspects: Vec<ItemAspectStats>,
    /// Up to ten gods with the most games holding the item, most first.
    /// For an item held in several slots, each god counts in the slot where
    /// it held the item most. `None` when the API does not publish the
    /// list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gods: Option<Vec<ItemGodStats>>,
}

/// Which shape an [`ItemUsageStats`] has.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum ItemStatsKind {
    /// An item or starter family, with its slot ranks.
    Item,
    /// An aspect, with its comparison against no-aspect games.
    Aspect,
    /// A kind this version of the crate does not know, as the API sent it.
    #[serde(untagged)]
    Unknown(String),
}

impl ItemStatsKind {
    /// The value the API uses for this kind, such as `"aspect"`.
    ///
    /// ```
    /// assert_eq!(smitebrain_api::ItemStatsKind::Aspect.as_str(), "aspect");
    /// ```
    pub fn as_str(&self) -> &str {
        match self {
            Self::Item => "item",
            Self::Aspect => "aspect",
            Self::Unknown(kind) => kind,
        }
    }
}

/// An item's record in one slot, with its place among that slot's items.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ItemSlotRank {
    /// The item's record in the slot: the same row
    /// [`Client::item_stats`](crate::Client::item_stats) lists.
    #[serde(flatten)]
    pub stats: ItemSlotStats,
    /// The item's place in this slot by use rate, starting at 1.
    pub slot_rank: u32,
    /// How many items the slot has rows for.
    pub slot_items: u32,
}

/// How one of an item's most frequent holders fares with it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ItemGodStats {
    /// God ID, such as `"god_5"`.
    pub god: String,
    /// The god's player-games holding the item that pass the filters.
    pub games: u64,
    /// How many of those games were won.
    pub wins: u64,
    /// Wins divided by games, from 0 to 1. `None` with no games.
    #[serde(default)]
    pub win_rate: Option<f64>,
    /// Share of this god's games that ended with the item, from 0 to 1.
    #[serde(default)]
    pub use_rate: Option<f64>,
}

/// One god's results with an aspect, next to the same god's games with
/// confirmed no aspect.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ItemAspectStats {
    /// Aspect ID, such as `"aspect_54"`.
    pub aspect: String,
    /// God ID of the god that played the aspect, such as `"god_25"`.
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
    /// Share of the god's games played with this aspect, from 0 to 1.
    #[serde(default)]
    pub use_rate: Option<f64>,
    /// The same god's games with confirmed no aspect.
    pub without_aspect: ItemAspectBaseline,
    /// The aspect's win rate minus the no-aspect win rate, from -1 to 1.
    /// `None` if either side has no games.
    #[serde(default)]
    pub delta: Option<f64>,
    /// The line of the aspect's text that matched an effect filter, when
    /// the API sends one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub excerpt: Option<String>,
}

/// A god's games with confirmed no aspect, which an aspect is measured
/// against.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ItemAspectBaseline {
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

/// The part of `meta` that `GET /v1/stats/items` adds to the release.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ItemStatsMeta {
    #[serde(default)]
    computed_at: Option<String>,
    #[serde(default)]
    sample: Option<StatsSample>,
    #[serde(default)]
    count: Option<RowCount>,
    #[serde(default)]
    names: BTreeMap<String, String>,
}

impl ItemStatsMeta {
    pub(crate) fn into_list(self, items: Vec<ItemSlotStats>) -> ItemStatsList {
        ItemStatsList {
            items,
            computed_at: self.computed_at,
            sample: self.sample,
            count: self.count,
            names: self.names,
        }
    }
}

/// The part of `meta` that `GET /v1/stats/items/{item}` adds to the release.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ItemStatsDetailMeta {
    #[serde(default)]
    computed_at: Option<String>,
    #[serde(default)]
    sample: Option<StatsSample>,
    #[serde(default)]
    names: BTreeMap<String, String>,
    #[serde(default)]
    requested: Option<RequestedItem>,
}

impl ItemStatsDetailMeta {
    pub(crate) fn into_detail(self, item: ItemUsageStats) -> ItemStatsDetail {
        ItemStatsDetail {
            item,
            computed_at: self.computed_at,
            sample: self.sample,
            names: self.names,
            requested: self.requested,
        }
    }
}
