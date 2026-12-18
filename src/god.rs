use serde::{Deserialize, Serialize};

use crate::Role;
use crate::god_profile::{Ability, BaseStat, GodAspect, GodRatings, GodScaling, Skin, XpThreshold};

/// Options for [`Client::gods`](crate::Client::gods).
///
/// Every field is optional. A field left as `None` is not sent, so the API's
/// own default applies.
///
/// ```
/// use smitebrain_api::GodsOptions;
///
/// let options = GodsOptions::new().release("r1797556484-e85ff0bde96f4bb4");
/// assert_eq!(options.release.as_deref(), Some("r1797556484-e85ff0bde96f4bb4"));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct GodsOptions {
    /// Pin the request to this release ID, as read from the manifest, so
    /// that several requests return one consistent data set. Unpinned, the
    /// API answers from its current release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<String>,
}

impl GodsOptions {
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

/// A god's full profile, as returned by `GET /v1/gods` for every god and by
/// `GET /v1/gods/{god}` for one: identity, classification and the kit
/// (abilities, base stats, aspects and skins).
///
/// A god that was removed from the game keeps only its reserved identity:
/// `id`, `name`, `slug`, `game_id`, `status` and `last_seen_patch`. Its other
/// fields are absent or empty.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct God {
    /// God ID, such as `"god_87"`. Use this to refer to the god elsewhere in
    /// the API.
    pub id: String,
    /// Display name, such as `"Thor"`.
    pub name: String,
    /// Current URL slug, such as `"thor"`.
    pub slug: String,
    /// The game's own numeric ID (its LegacyId), if one is known.
    #[serde(default)]
    pub game_id: Option<u64>,
    /// Whether the god is in the game catalogue.
    pub status: GodStatus,
    /// Last patch the god was in the catalogue. Present only for removed gods.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_seen_patch: Option<String>,
    /// Title shown in the game, such as `"God of Thunder"`.
    #[serde(default)]
    pub title: Option<String>,
    /// Display name of the pantheon, such as `"Norse"`.
    #[serde(default)]
    pub pantheon: Option<String>,
    /// The game's one-line tagline.
    #[serde(default)]
    pub summary: Option<String>,
    /// The game's short biography.
    #[serde(default)]
    pub bio: Option<String>,
    /// The game's longer story.
    #[serde(default)]
    pub lore: Option<String>,
    /// Roles the game recommends, strongest first.
    #[serde(default)]
    pub recommended_roles: Vec<Role>,
    /// Basic attack range category.
    #[serde(default)]
    pub range: Option<AttackRange>,
    /// Basic attack damage type.
    #[serde(default)]
    pub basic_attack: Option<DamageType>,
    /// The god's primary resource.
    #[serde(default)]
    pub resource: Option<Resource>,
    /// Character archetypes assigned by the game, such as `"warrior"`.
    /// `None` if the game files do not say.
    #[serde(default)]
    pub classes: Option<Vec<String>>,
    /// Gameplay tags from the game files, such as `"lockdown"`.
    #[serde(default)]
    pub descriptors: Vec<String>,
    /// ID of the base skin, such as `"skin_726"`, if the catalogue
    /// identifies it.
    #[serde(default)]
    pub default_skin: Option<String>,
    /// URL of the god's icon, or `None` if no image was published. Use it
    /// verbatim; do not build media URLs yourself.
    #[serde(default)]
    pub icon: Option<String>,
    /// The god's page on smitebrain.com.
    #[serde(default)]
    pub url: Option<String>,
    /// The game's ratings of the god's offense, defense and abilities.
    /// `None` for a removed god.
    #[serde(default)]
    pub ratings: Option<GodRatings>,
    /// The game's ratings of how well the god uses Strength and
    /// Intelligence. `None` for a removed god.
    #[serde(default)]
    pub scaling: Option<GodScaling>,
    /// How each base stat grows with level, one curve per stat.
    #[serde(default)]
    pub base_stats: Vec<BaseStat>,
    /// The total in-match XP needed to reach each level, by ascending level.
    #[serde(default)]
    pub xp_to_reach: Vec<XpThreshold>,
    /// The default kit, in slot order: the passive first, then the standard
    /// abilities, then the ultimate.
    #[serde(default)]
    pub abilities: Vec<Ability>,
    /// Abilities that a stance or form swaps in for default ones. Each names
    /// its [`stance`](Ability::stance) and replaces the default ability in
    /// the same [`slot`](Ability::slot). Empty for most gods.
    #[serde(default)]
    pub alternate_abilities: Vec<Ability>,
    /// The aspects the god can take. Empty if it has none.
    #[serde(default)]
    pub aspects: Vec<GodAspect>,
    /// The god's skins. [`default_skin`](Self::default_skin) names the base
    /// one.
    #[serde(default)]
    pub skins: Vec<Skin>,
}

/// Whether a god is in the game catalogue.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum GodStatus {
    /// Present in the game catalogue.
    Active,
    /// Removed from the game; only the reserved identity remains.
    Removed,
    /// A status this version of the crate does not know, as the API sent it.
    #[serde(untagged)]
    Unknown(String),
}

/// A god's basic attack range category.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum AttackRange {
    /// Melee basic attacks.
    Melee,
    /// Ranged basic attacks.
    Ranged,
    /// A range this version of the crate does not know, as the API sent it.
    #[serde(untagged)]
    Unknown(String),
}

/// A damage type.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum DamageType {
    /// Physical damage.
    Physical,
    /// Magical damage.
    Magical,
    /// A damage type this version of the crate does not know, as the API
    /// sent it.
    #[serde(untagged)]
    Unknown(String),
}

/// The primary resource a god spends on abilities.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum Resource {
    /// Mana, the usual resource.
    Mana,
    /// Spirit.
    Spirit,
    /// Rage.
    Rage,
    /// Health.
    Health,
    /// Omi.
    Omi,
    /// A resource this version of the crate does not know, as the API sent
    /// it.
    #[serde(untagged)]
    Unknown(String),
}
