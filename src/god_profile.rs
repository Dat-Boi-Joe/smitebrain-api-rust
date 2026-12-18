//! The single-god endpoint's options and the kit a [`God`](crate::God)
//! carries: abilities, base stats, ratings, aspects and skins.

use serde::{Deserialize, Serialize};

/// Options for [`Client::god`](crate::Client::god).
///
/// Every field is optional. A field left as `None` is not sent, so the API's
/// own default applies.
///
/// ```
/// use smitebrain_api::GodOptions;
///
/// let options = GodOptions::new().release("r1797556484-e85ff0bde96f4bb4");
/// assert_eq!(options.release.as_deref(), Some("r1797556484-e85ff0bde96f4bb4"));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct GodOptions {
    /// Pin the request to this release ID, as read from the manifest, so
    /// that several requests return one consistent data set. Unpinned, the
    /// API answers from its current release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<String>,
}

impl GodOptions {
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

/// A game stat that a god's kit refers to: the stat a
/// [`BaseStat`] curve describes, or the stat an ability
/// [scales with](ScalingTerm).
///
/// These are the game's own keys, and new ones may appear.
///
/// ```
/// assert_eq!(
///     smitebrain_api::KitStat::PhysicalProtection.as_str(),
///     "physicalProtection"
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum KitStat {
    /// Maximum health.
    Health,
    /// Maximum mana.
    Mana,
    /// Health regenerated over time.
    HealthRegen,
    /// Mana regenerated over time.
    ManaRegen,
    /// Protection against physical damage.
    PhysicalProtection,
    /// Protection against magical damage.
    MagicalProtection,
    /// Movement speed.
    MovementSpeed,
    /// Basic attacks per second before attack speed bonuses.
    BaseAttackSpeed,
    /// Basic attack damage.
    AttackDamage,
    /// Attack speed bonus, in percent.
    AttackSpeed,
    /// Strength. Abilities scale with it; it is not a base stat.
    Strength,
    /// Intelligence. Abilities scale with it; it is not a base stat.
    Intelligence,
    /// The god's level. Some abilities scale with it.
    Level,
    /// Physical protection gained from items. Some abilities scale with it.
    PhysicalProtectionItem,
    /// Magical protection gained from items. Some abilities scale with it.
    MagicalProtectionItem,
    /// A stat this version of the crate does not know, as the API sent it.
    #[serde(untagged)]
    Unknown(String),
}

impl KitStat {
    /// The key the API uses for this stat, such as `"physicalProtection"`.
    pub fn as_str(&self) -> &str {
        match self {
            Self::Health => "health",
            Self::Mana => "mana",
            Self::HealthRegen => "healthRegen",
            Self::ManaRegen => "manaRegen",
            Self::PhysicalProtection => "physicalProtection",
            Self::MagicalProtection => "magicalProtection",
            Self::MovementSpeed => "movementSpeed",
            Self::BaseAttackSpeed => "baseAttackSpeed",
            Self::AttackDamage => "attackDamage",
            Self::AttackSpeed => "attackSpeed",
            Self::Strength => "strength",
            Self::Intelligence => "intelligence",
            Self::Level => "level",
            Self::PhysicalProtectionItem => "physicalProtectionItem",
            Self::MagicalProtectionItem => "magicalProtectionItem",
            Self::Unknown(stat) => stat,
        }
    }
}

/// The game's ratings of a god's offense, defense and abilities, usually
/// from 1 to 5.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct GodRatings {
    /// How much damage the god deals.
    pub offense: Rating,
    /// How much damage the god withstands.
    pub defense: Rating,
    /// How much the god relies on abilities.
    pub ability: Rating,
}

/// One of a god's [ratings](GodRatings): where the god starts a match and
/// what it can grow into.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Rating {
    /// The starting rating, or `None` if the game files do not say.
    #[serde(default)]
    pub start: Option<f64>,
    /// The potential rating, or `None` if the game files do not say.
    #[serde(default)]
    pub potential: Option<f64>,
}

/// The game's ratings of how well a god uses Strength and Intelligence,
/// usually from 1 to 5. These are not ability coefficients; for those see
/// [`AbilityScaling`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct GodScaling {
    /// The Strength rating, or `None` if the game files do not say.
    #[serde(default)]
    pub strength: Option<f64>,
    /// The Intelligence rating, or `None` if the game files do not say.
    #[serde(default)]
    pub intelligence: Option<f64>,
}

/// How one of a god's base stats grows with level.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct BaseStat {
    /// The stat the curve describes.
    pub stat: KitStat,
    /// Points on the curve, by ascending level. Interpolate linearly between
    /// them for the levels in between.
    #[serde(default)]
    pub points: Vec<StatPoint>,
}

/// A point on a [`BaseStat`] curve: the stat's value at one level.
///
/// The API sends it as a `[level, value]` pair, and it serializes as one.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(from = "(u32, f64)", into = "(u32, f64)")]
pub struct StatPoint {
    /// The god's level, from 1.
    pub level: u32,
    /// The stat's value at that level.
    pub value: f64,
}

impl From<(u32, f64)> for StatPoint {
    fn from((level, value): (u32, f64)) -> Self {
        Self { level, value }
    }
}

impl From<StatPoint> for (u32, f64) {
    fn from(point: StatPoint) -> Self {
        (point.level, point.value)
    }
}

/// The total in-match XP a god needs to reach a level.
///
/// The API sends it as a `[level, cumulativeXp]` pair, and it serializes as
/// one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(from = "(u32, u64)", into = "(u32, u64)")]
pub struct XpThreshold {
    /// The level reached.
    pub level: u32,
    /// The cumulative XP needed to reach it. Level 1 needs none.
    pub xp: u64,
}

impl From<(u32, u64)> for XpThreshold {
    fn from((level, xp): (u32, u64)) -> Self {
        Self { level, xp }
    }
}

impl From<XpThreshold> for (u32, u64) {
    fn from(threshold: XpThreshold) -> Self {
        (threshold.level, threshold.xp)
    }
}

/// One ability of a god's kit.
///
/// The same type describes the default kit
/// ([`God::abilities`](crate::God::abilities)) and the abilities a stance or
/// form swaps in
/// ([`God::alternate_abilities`](crate::God::alternate_abilities)); only the
/// latter have a [`stance`](Self::stance).
///
/// Lists named `by_rank` hold one number per ability rank, or a single
/// number when the value is the same at every rank.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Ability {
    /// Index in game order: 0 is the passive, 1 to 3 the standard abilities,
    /// 4 and up the ultimates. An alternate ability replaces the default
    /// ability in the same slot.
    pub slot: u32,
    /// Whether this is a passive, a standard ability or an ultimate.
    pub kind: AbilityKind,
    /// The game's short effect label, such as `"Stun"`. The labels are
    /// free text from the game files.
    #[serde(default)]
    pub effect: Option<String>,
    /// Display name, such as `"Tectonic Rift"`.
    pub name: String,
    /// The tooltip, with its rank values written out, when known.
    #[serde(default)]
    pub description: Option<String>,
    /// Cooldown in seconds: one number per rank when it varies, a single
    /// number when it does not, `None` when the ability has none.
    #[serde(default)]
    pub cooldown: Option<Vec<f64>>,
    /// What the ability costs to use. Empty when it is free.
    #[serde(default)]
    pub costs: Vec<AbilityCost>,
    /// The numbers behind the tooltip, such as damage by rank.
    #[serde(default)]
    pub values: Vec<AbilityValue>,
    /// How the ability's values grow with the god's stats.
    #[serde(default)]
    pub scalings: Vec<AbilityScaling>,
    /// URL of the ability's icon, or `None` if no image was published, which
    /// is common for alternate abilities. Use it verbatim; do not build
    /// media URLs yourself.
    #[serde(default)]
    pub icon: Option<String>,
    /// The stance or form in which this ability is available, such as
    /// `"Light Stance"`. `None` for abilities of the default kit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stance: Option<String>,
}

/// Whether an ability is a passive, a standard ability or an ultimate.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum AbilityKind {
    /// The passive, at slot 0.
    Passive,
    /// A standard ability, at slots 1 to 3.
    Ability,
    /// An ultimate, at slot 4 and up.
    Ultimate,
    /// A kind this version of the crate does not know, as the API sent it.
    #[serde(untagged)]
    Unknown(String),
}

/// One cost of using an [`Ability`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct AbilityCost {
    /// The game's label for the cost, usually `"Cost"`. What is spent is the
    /// god's primary [`resource`](crate::God::resource).
    pub label: String,
    /// The cost at each rank.
    #[serde(default)]
    pub by_rank: Vec<f64>,
}

/// One named number of an [`Ability`], such as its damage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct AbilityValue {
    /// The game's label for the value, such as `"Damage"`.
    pub name: String,
    /// The value at each rank.
    #[serde(default)]
    pub by_rank: Vec<f64>,
}

/// How one value of an [`Ability`] grows with the god's stats.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct AbilityScaling {
    /// The game's internal name for the scaling, such as `"Damage_Scaling"`.
    pub name: String,
    /// The stats that contribute, each with its coefficient.
    #[serde(default)]
    pub terms: Vec<ScalingTerm>,
}

/// One stat's contribution to an [`AbilityScaling`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ScalingTerm {
    /// The stat scaled with, or `None` if the game files do not name it.
    #[serde(default)]
    pub stat: Option<KitStat>,
    /// The raw coefficient at each rank: `0.25` means 25% of the stat.
    #[serde(default)]
    pub by_rank: Vec<f64>,
}

/// An aspect a god can take: an alternative way to play the god.
///
/// Its `id` is also the aspect's ID in the item catalogue.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct GodAspect {
    /// Aspect ID, such as `"aspect_31"`.
    pub id: String,
    /// The game's own numeric ID (its LegacyId), if one is known.
    #[serde(default)]
    pub game_id: Option<u64>,
    /// Current URL slug, such as `"aspect-of-thunderstruck"`.
    pub slug: String,
    /// Display name, such as `"Aspect of Thunderstruck"`.
    pub name: String,
    /// What the aspect changes, if the game files say.
    #[serde(default)]
    pub description: Option<String>,
    /// URL of the aspect's icon, or `None` if no image was published. Use it
    /// verbatim; do not build media URLs yourself.
    #[serde(default)]
    pub icon: Option<String>,
}

/// A skin of a god, with its recolors.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Skin {
    /// Skin ID, such as `"skin_642"`.
    pub id: String,
    /// The game's own numeric ID (its LegacyId), if one is known.
    #[serde(default)]
    pub game_id: Option<u64>,
    /// Display name, such as `"Frosted Fury"`.
    pub name: String,
    /// The game's numeric collection tier, or `None` if the game files do
    /// not say. The tiers have no published names.
    #[serde(default)]
    pub rarity: Option<u32>,
    /// How the skin was tagged as acquired, such as `"cross gen"`, or `None`
    /// if untagged. It does not say whether the skin is still available.
    #[serde(default)]
    pub source: Option<String>,
    /// The skin's recolors. Empty when it has none.
    #[serde(default)]
    pub recolors: Vec<SkinRecolor>,
    /// URL of the skin's card art, or `None` if no image was published. Use
    /// it verbatim; do not build media URLs yourself.
    #[serde(default)]
    pub image: Option<String>,
}

/// A recolor of a [`Skin`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct SkinRecolor {
    /// Skin ID of the recolor, such as `"skin_3"`.
    pub id: String,
    /// The game's own numeric ID (its LegacyId), if one is known.
    #[serde(default)]
    pub game_id: Option<u64>,
    /// Display name, such as `"Soul Piercer - Frigid Warden"`.
    pub name: String,
}

/// `segment` percent-encoded so that it stays one path segment whatever it
/// contains: only ASCII letters, digits, `-`, `.`, `_` and `~` are kept.
pub(crate) fn encode_path_segment(segment: &str) -> String {
    use std::fmt::Write;

    let mut encoded = String::with_capacity(segment.len());
    for byte in segment.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(char::from(byte));
        } else {
            // Writing to a `String` cannot fail.
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}
