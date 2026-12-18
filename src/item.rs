use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Role;

/// Options for [`Client::items`](crate::Client::items).
///
/// Every field is optional. A field left as `None` is not sent, so the API's
/// own default applies.
///
/// ```
/// use smitebrain_api::ItemsOptions;
///
/// let options = ItemsOptions::new().release("r1797556484-e85ff0bde96f4bb4");
/// assert_eq!(options.release.as_deref(), Some("r1797556484-e85ff0bde96f4bb4"));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ItemsOptions {
    /// Pin the request to this release ID, as read from the manifest, so
    /// that several requests return one consistent data set. Unpinned, the
    /// API answers from its current release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<String>,
}

impl ItemsOptions {
    /// No options: the API's defaults apply.
    pub fn new() -> Self {
        Self::default()
    }

    /// Pin the request to this release ID, as read from the manifest.
    pub fn release(mut self, release: impl Into<String>) -> Self {
        self.release = Some(release.into());
        self
    }
}

/// Options for [`Client::item`](crate::Client::item).
///
/// Every field is optional. A field left as `None` is not sent, so the API's
/// own default applies.
///
/// ```
/// use smitebrain_api::ItemOptions;
///
/// let options = ItemOptions::new().release("r1797556484-e85ff0bde96f4bb4");
/// assert_eq!(options.release.as_deref(), Some("r1797556484-e85ff0bde96f4bb4"));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ItemOptions {
    /// Pin the request to this release ID, as read from the manifest, so
    /// that several requests return one consistent data set. Unpinned, the
    /// API answers from its current release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<String>,
}

impl ItemOptions {
    /// No options: the API's defaults apply.
    pub fn new() -> Self {
        Self::default()
    }

    /// Pin the request to this release ID, as read from the manifest.
    pub fn release(mut self, release: impl Into<String>) -> Self {
        self.release = Some(release.into());
        self
    }
}

/// A piece of equipment from the catalogue, as returned by `GET /v1/items`
/// and `GET /v1/items/{item}`.
///
/// The catalogue holds more than shop items: starters, relics, curios,
/// consumables, god-specific items and aspects are all here, told apart by
/// [`item_type`](Self::item_type). Builds refer to all of them by `id`.
///
/// An item that was removed from the game keeps only its reserved identity:
/// `id`, `name`, `slug`, `game_id`, `status`, `last_seen_patch` and
/// `item_type`. Its other fields are absent or empty.
///
/// ```no_run
/// # async fn run() -> Result<(), smitebrain_api::Error> {
/// use smitebrain_api::{Client, ItemType, ItemsOptions};
///
/// let items = Client::new().items(ItemsOptions::default()).await?.data;
/// for item in items.iter().filter(|item| item.item_type == ItemType::Relic) {
///     println!("{} {} {:?}", item.id, item.name, item.icon);
/// }
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Item {
    /// Item ID, such as `"item_11"`, or aspect ID, such as `"aspect_14"`.
    /// Use this to refer to the item elsewhere in the API.
    pub id: String,
    /// Display name, such as `"Bloodforge"`.
    pub name: String,
    /// Current URL slug, such as `"bloodforge"`.
    pub slug: String,
    /// The game's own numeric ID (its LegacyId), if one is known.
    #[serde(default)]
    pub game_id: Option<u64>,
    /// Whether the item is in the game catalogue.
    pub status: ItemStatus,
    /// Last patch the item was in the catalogue. Present only for removed
    /// items.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_seen_patch: Option<String>,
    /// The kind of equipment: shop item, starter, relic, aspect and so on.
    /// For a removed item, the last known kind. The API calls this `type`.
    #[serde(rename = "type")]
    pub item_type: ItemType,
    /// ID of the god that owns an aspect or a god-specific item, such as
    /// `"god_5"`. `None` for equipment any god can use, or if no owner is
    /// known.
    #[serde(default)]
    pub god: Option<String>,
    /// Numeric shop tier, 1 to 3 in the current catalogue. `None` if the
    /// game assigns no tier, as for starters, relics and aspects.
    #[serde(default)]
    pub tier: Option<u32>,
    /// Total cost in gold. `None` if the item is not bought with gold.
    #[serde(default)]
    pub cost: Option<u32>,
    /// The extra gold needed to finish the recipe once its direct
    /// ingredients ([`builds_from`](Self::builds_from)) are owned.
    #[serde(default)]
    pub combine_cost: Option<u32>,
    /// Minimum in-match god level the recipe needs. `None` if it has no
    /// level gate.
    #[serde(default)]
    pub level_required: Option<u32>,
    /// Whether the item has an effect the player triggers.
    #[serde(default)]
    pub has_active_effect: bool,
    /// Cooldown in seconds. `None` if the description states no numeric
    /// cooldown.
    #[serde(default)]
    pub cooldown: Option<f64>,
    /// The stat bonuses the item grants.
    #[serde(default)]
    pub stats: Vec<ItemStat>,
    /// Key of the stat the item's primary shop tag names, such as
    /// `"lifesteal"`, if it names one.
    #[serde(default)]
    pub primary_stat: Option<String>,
    /// The game's short tooltip.
    #[serde(default)]
    pub summary: Option<String>,
    /// The item's effect text. It can span several lines.
    #[serde(default)]
    pub description: Option<String>,
    /// Effect tags from the game files, such as `"active items"`.
    #[serde(default)]
    pub keywords: Vec<String>,
    /// The filters the in-game shop lists the item under.
    #[serde(default)]
    pub shop: ItemShop,
    /// IDs of the direct recipe ingredients. An ingredient needed twice is
    /// listed twice.
    #[serde(default)]
    pub builds_from: Vec<String>,
    /// IDs of the direct upgrades that use this item as an ingredient.
    #[serde(default)]
    pub builds_into: Vec<String>,
    /// For an upgraded starter or relic, the ID of its base starter or
    /// relic.
    #[serde(default)]
    pub upgrade_of: Option<String>,
    /// URL of the item's icon, or `None` if no image was published. Use it
    /// verbatim; do not build media URLs yourself.
    #[serde(default)]
    pub icon: Option<String>,
    /// The item's page on smitebrain.com.
    #[serde(default)]
    pub url: Option<String>,
}

/// Whether an item is in the game catalogue.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum ItemStatus {
    /// Present in the game catalogue.
    Active,
    /// Removed from the game; only the reserved identity remains.
    Removed,
    /// A status this version of the crate does not know, as the API sent it.
    #[serde(untagged)]
    Unknown(String),
}

/// The kind of equipment an [`Item`] is.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum ItemType {
    /// An ordinary shop item.
    Item,
    /// A starter item, or an upgrade of one.
    Starter,
    /// A relic, or an upgrade of one.
    Relic,
    /// An item for the ward slot.
    Curio,
    /// A consumable, such as a potion or a ward.
    Consumable,
    /// An item only one god can use (`"god-item"` in the API).
    GodItem,
    /// A god's aspect. Its ID starts with `aspect_`.
    Aspect,
    /// A kind this version of the crate does not know, as the API sent it.
    #[serde(untagged)]
    Unknown(String),
}

impl ItemType {
    /// The value the API uses for this kind, such as `"god-item"`.
    ///
    /// ```
    /// assert_eq!(smitebrain_api::ItemType::GodItem.as_str(), "god-item");
    /// ```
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

/// One stat bonus an [`Item`] grants.
///
/// ```no_run
/// # async fn run() -> Result<(), smitebrain_api::Error> {
/// use smitebrain_api::{Client, ItemOptions, StatUnit};
///
/// let detail = Client::new().item("Bloodforge", ItemOptions::default()).await?.data;
/// for stat in &detail.item.stats {
///     match stat.unit {
///         StatUnit::Percent => println!("+{}% {}", stat.value, stat.label),
///         _ => println!("+{} {}", stat.value, stat.label),
///     }
/// }
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ItemStat {
    /// Stat key, such as `"lifesteal"`. The same keys appear in shop filters
    /// and ability scaling. New keys can appear.
    pub stat: String,
    /// Display label, such as `"Lifesteal"`.
    pub label: String,
    /// Size of the bonus, in [`unit`](Self::unit).
    pub value: f64,
    /// Whether `value` is in points or percent. Flat and percent
    /// penetration share one stat key, so check this before adding values.
    pub unit: StatUnit,
}

/// The unit of an [`ItemStat`] value.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum StatUnit {
    /// A raw point value.
    Flat,
    /// A percentage: `20` means 20%, not `0.20`.
    Percent,
    /// A unit this version of the crate does not know, as the API sent it.
    #[serde(untagged)]
    Unknown(String),
}

/// The in-game shop filters an [`Item`] is listed under.
///
/// All three lists are empty for equipment the shop does not sell, such as
/// aspects, and for removed items.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ItemShop {
    /// Shop categories, such as `"tier3"`, `"offensive"` or `"relic"`. New
    /// category names can appear.
    #[serde(default)]
    pub categories: Vec<String>,
    /// The lanes whose shop filter shows the item.
    #[serde(default)]
    pub roles: Vec<Role>,
    /// Stat keys of the shop's stat filters that show the item. An item can
    /// match a filter without granting that stat directly, so this is not
    /// the list of its bonuses: see [`Item::stats`] for those.
    #[serde(default)]
    pub stats: Vec<String>,
}

/// One item with the display names of everything its recipe refers to, as
/// returned by [`Client::item`](crate::Client::item).
///
/// ```no_run
/// # async fn run() -> Result<(), smitebrain_api::Error> {
/// use smitebrain_api::{Client, ItemOptions};
///
/// let detail = Client::new().item("item_2", ItemOptions::default()).await?.data;
/// println!("{} builds from:", detail.item.name);
/// for id in &detail.item.builds_from {
///     println!("  {}", detail.names.get(id).map_or("?", String::as_str));
/// }
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ItemDetail {
    /// The item.
    pub item: Item,
    /// Display names of the IDs in this response, keyed by ID: the item
    /// itself, its recipe ingredients and upgrades, and its god if it has
    /// one.
    #[serde(default)]
    pub names: BTreeMap<String, String>,
    /// What the request asked for and what it matched. Present only when
    /// the item was found by a partial name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requested: Option<RequestedItem>,
}

/// How a partial name in a request was resolved to an item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct RequestedItem {
    /// The identifier the request used.
    pub input: String,
    /// ID of the item it matched.
    pub id: String,
    /// Display name of the item it matched.
    pub name: String,
}

/// The `meta` fields of a single item response, besides the release.
#[derive(Deserialize)]
pub(crate) struct ItemMeta {
    #[serde(default)]
    names: BTreeMap<String, String>,
    #[serde(default)]
    requested: Option<RequestedItem>,
}

impl ItemMeta {
    pub(crate) fn into_detail(self, item: Item) -> ItemDetail {
        ItemDetail {
            item,
            names: self.names,
            requested: self.requested,
        }
    }
}

/// `identifier` as one URL path segment: everything outside the unreserved
/// characters is percent-encoded, so a name with a space, a slash or a
/// question mark stays one segment.
pub(crate) fn path_segment(identifier: &str) -> String {
    let mut segment = String::with_capacity(identifier.len());
    for byte in identifier.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            segment.push(char::from(byte));
        } else {
            segment.push_str(&format!("%{byte:02X}"));
        }
    }
    segment
}
