//! Recent builds: what players ended real ranked Conquest matches holding.
//! `GET /v1/recent-builds/{god}` returns them for one god and
//! `GET /v1/recent-builds` for every god at once.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{ItemType, Role, RoleFilter, StatsWindow};

/// A match result to filter recent builds by.
///
/// ```
/// assert_eq!(smitebrain_api::BuildResultFilter::Win.as_str(), "win");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BuildResultFilter {
    /// Only builds from matches the god's team won.
    Win,
    /// Only builds from matches the god's team lost.
    Loss,
}

impl BuildResultFilter {
    /// The value the API uses for this filter: `"win"` or `"loss"`.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Win => "win",
            Self::Loss => "loss",
        }
    }
}

/// Optional filters for
/// [`Client::bulk_recent_builds`](crate::Client::bulk_recent_builds).
///
/// Every field is optional. A field left as `None` is not sent, so the API's
/// own default applies.
///
/// ```
/// use smitebrain_api::{BulkRecentBuildsOptions, Role, StatsWindow};
///
/// let options = BulkRecentBuildsOptions::new()
///     .role(Role::Support)
///     .window(StatsWindow::Days7)
///     .release("r1797556484-e85ff0bde96f4bb4");
/// assert_eq!(options.role, Some(Role::Support));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct BulkRecentBuildsOptions {
    /// Keep only builds played in this role. The API default is all roles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<Role>,
    /// The time window the matches were played in. The API default is the
    /// last 30 days, which is also the longest: builds are not kept longer.
    /// A patch ID works only for a patch that still has kept builds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<StatsWindow>,
    /// Pin the request to this release ID, as read from the manifest, so
    /// that several requests return one consistent data set. Unpinned, the
    /// API answers from its current release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<String>,
}

impl BulkRecentBuildsOptions {
    /// No filters: the API's defaults apply.
    pub fn new() -> Self {
        Self::default()
    }

    /// Keep only builds played in this role.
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

/// Optional filters for
/// [`Client::god_recent_builds`](crate::Client::god_recent_builds).
///
/// Every field is optional. A field left as `None` is not sent, so the API's
/// own default applies.
///
/// ```
/// use smitebrain_api::{BuildResultFilter, GodRecentBuildsOptions, RoleFilter, StatsWindow};
///
/// let options = GodRecentBuildsOptions::new()
///     .role(RoleFilter::Main)
///     .window(StatsWindow::CurrentPatch)
///     .result(BuildResultFilter::Win)
///     .limit(5);
/// assert_eq!(options.limit, Some(5));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct GodRecentBuildsOptions {
    /// Keep only builds played in this role, or in the god's main role. The
    /// API default is all roles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<RoleFilter>,
    /// The time window the matches were played in. The API default is the
    /// last 30 days, which is also the longest: builds are not kept longer.
    /// A patch ID works only for a patch that still has kept builds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<StatsWindow>,
    /// Keep only builds from wins, or only from losses. The API default is
    /// both.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<BuildResultFilter>,
    /// Return at most this many builds, newest first, from 1 to 500. The API
    /// default is every build.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// Pin the request to this release ID, as read from the manifest, so
    /// that several requests return one consistent data set. Unpinned, the
    /// API answers from its current release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<String>,
}

impl GodRecentBuildsOptions {
    /// No filters: the API's defaults apply.
    pub fn new() -> Self {
        Self::default()
    }

    /// Keep only builds played in this role. Pass a [`Role`], or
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

    /// Keep only builds from wins, or only from losses.
    pub fn result(mut self, result: BuildResultFilter) -> Self {
        self.result = Some(result);
        self
    }

    /// Return at most this many builds, newest first, from 1 to 500.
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

/// One god's recent builds, as returned by `GET /v1/recent-builds/{god}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct GodRecentBuilds {
    /// God ID, such as `"god_18"`.
    pub god: String,
    /// The god's builds, newest first. With a role filter they are that
    /// role's builds; without one, every role's.
    pub builds: Vec<RecentBuild>,
    /// When the builds were computed, as an RFC 3339 timestamp.
    #[serde(default)]
    pub computed_at: Option<String>,
    /// The rank, role, window and result the builds were selected by.
    #[serde(default)]
    pub scope: Option<BuildScope>,
    /// How many builds matched the filters and how many were returned.
    #[serde(default)]
    pub count: Option<BuildCount>,
    /// Display names of the god, item and aspect IDs in this response, keyed
    /// by ID.
    #[serde(default)]
    pub names: BTreeMap<String, String>,
}

/// Recent builds of every god, as returned by `GET /v1/recent-builds`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct RecentBuildsList {
    /// One entry per god with kept builds.
    pub gods: Vec<GodBuilds>,
    /// When the builds were computed, as an RFC 3339 timestamp.
    #[serde(default)]
    pub computed_at: Option<String>,
    /// The rank, role and window the builds were selected by.
    #[serde(default)]
    pub scope: Option<BuildScope>,
    /// How many builds matched the filters and how many were returned. The
    /// counts are of builds across all gods, not of gods.
    #[serde(default)]
    pub count: Option<BuildCount>,
    /// Display names of the god, item and aspect IDs in this response, keyed
    /// by ID.
    #[serde(default)]
    pub names: BTreeMap<String, String>,
}

/// The recent builds of one god within a [`RecentBuildsList`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct GodBuilds {
    /// God ID, such as `"god_83"`.
    pub god: String,
    /// The god's builds.
    pub builds: Vec<RecentBuild>,
}

/// What one player ended one finished ranked Conquest match holding, and
/// who they played against.
///
/// Builds carry no player name, match ID, exact time or SR.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct RecentBuild {
    /// The UTC date the match started, such as `"2026-12-17"`.
    pub played_on: String,
    /// ID of the patch the match was played on, such as `"ob50"`. `None`
    /// outside known patch dates.
    #[serde(default)]
    pub patch: Option<String>,
    /// The role the god was played in.
    pub role: Role,
    /// Whether the god's team won.
    pub result: BuildResult,
    /// Aspect ID, such as `"aspect_27"`. `None` means no aspect when
    /// `aspect_known` is `true`, and an unknown one when it is `false`.
    #[serde(default)]
    pub aspect: Option<String>,
    /// `false` when the aspect was not reported or could not be identified.
    pub aspect_known: bool,
    /// The equipment held at the end of the match, in display order: the
    /// aspect if one was played, the starter, the relic, the main inventory
    /// by position, then curios. Unknown slots come last. This is not the
    /// order the items were bought in, which the API does not know.
    #[serde(default)]
    pub equipment: Vec<BuildEquipment>,
    /// God IDs of the known enemy gods, lowest ID number first.
    #[serde(default)]
    pub opponents: Vec<String>,
}

/// One equipment slot of a [`RecentBuild`] and the item in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct BuildEquipment {
    /// The slot the equipment was held in.
    pub slot: BuildSlot,
    /// Display position within the inventory: main items start at 1; Vulcan
    /// mods and curios follow at 7, or after the last main item. `None` for
    /// the starter, relic and aspect slots, for unknown slots and for
    /// derived equipment. It is not the purchase order.
    #[serde(default)]
    pub position: Option<u32>,
    /// Item ID (`"item_110"`) or aspect ID (`"aspect_27"`). `None` means
    /// the slot was reported but the item in it was not identified.
    #[serde(default)]
    pub item: Option<String>,
    /// What the catalogue says the item is, or `None` if it is not known.
    /// The API calls this field `type`.
    #[serde(default, rename = "type")]
    pub kind: Option<ItemType>,
    /// Shop tier. `None` if the shop assigns the item no tier or the item is
    /// unknown.
    #[serde(default)]
    pub tier: Option<u32>,
    /// `true` for equipment the god granted rather than the player bought,
    /// such as Genie's Lamp. The API leaves the field out otherwise.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub derived: bool,
}

/// The slot a [`BuildEquipment`] was held in.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum BuildSlot {
    /// The starter slot.
    Starter,
    /// The relic slot.
    Relic,
    /// The god's aspect.
    Aspect,
    /// The main inventory.
    Core,
    /// The curio slot.
    Curio,
    /// A slot the match report did not identify (`"unknown"` in the API).
    #[serde(rename = "unknown")]
    Unidentified,
    /// A slot this version of the crate does not know, as the API sent it.
    #[serde(untagged)]
    Unknown(String),
}

impl BuildSlot {
    /// The value the API uses for this slot, such as `"core"`.
    ///
    /// ```
    /// use smitebrain_api::BuildSlot;
    ///
    /// assert_eq!(BuildSlot::Core.as_str(), "core");
    /// assert_eq!(BuildSlot::Unidentified.as_str(), "unknown");
    /// ```
    pub fn as_str(&self) -> &str {
        match self {
            Self::Starter => "starter",
            Self::Relic => "relic",
            Self::Aspect => "aspect",
            Self::Core => "core",
            Self::Curio => "curio",
            Self::Unidentified => "unknown",
            Self::Unknown(slot) => slot,
        }
    }
}

/// How a match ended for the god's team.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum BuildResult {
    /// The god's team won.
    Win,
    /// The god's team lost.
    Loss,
    /// A result this version of the crate does not know, as the API sent it.
    #[serde(untagged)]
    Unknown(String),
}

impl BuildResult {
    /// The value the API uses for this result, such as `"win"`.
    ///
    /// ```
    /// assert_eq!(smitebrain_api::BuildResult::Loss.as_str(), "loss");
    /// ```
    pub fn as_str(&self) -> &str {
        match self {
            Self::Win => "win",
            Self::Loss => "loss",
            Self::Unknown(result) => result,
        }
    }
}

/// The rank, role, window and result recent builds were selected by.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct BuildScope {
    /// The rank floor.
    pub rank: BuildRankScope,
    /// The role the builds were narrowed to, or `None` for all roles. When
    /// the request asked for the god's main role, this is the role that
    /// resolved to.
    #[serde(default)]
    pub role: Option<Role>,
    /// [`RoleFilter::Main`] when the request asked for the god's main role.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role_requested: Option<RoleFilter>,
    /// The time window.
    pub window: BuildWindow,
    /// The result filter the request set, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<BuildResult>,
}

/// The rank floor of a [`BuildScope`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct BuildRankScope {
    /// Rank ID, such as `"master"`.
    pub id: String,
    /// Lowest SR included.
    pub min_sr: u32,
}

/// The time window of a [`BuildScope`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct BuildWindow {
    /// The window ID the request selected, such as `"30d"`.
    pub id: String,
    /// The patch the window selects, or `None` for a rolling window.
    #[serde(default)]
    pub patch: Option<String>,
    /// Inclusive start of the window, as an RFC 3339 timestamp in UTC.
    pub starts_at: String,
    /// Exclusive end of the window, as an RFC 3339 timestamp in UTC: the
    /// publication cutoff or the end of the patch, whichever came first.
    pub ends_at: String,
    /// IDs of the patches the window covers, oldest first.
    #[serde(default)]
    pub patches: Vec<String>,
}

/// How many builds a recent-builds response matched and returned. The counts
/// are of builds, not of gods.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct BuildCount {
    /// Kept builds that passed the filters, before the limit.
    pub matched: u64,
    /// Builds returned after the limit, across all gods in the response.
    pub returned: u64,
    /// The most builds the API keeps per god, rank floor and role.
    pub kept: u64,
}

/// The part of `meta` the recent-builds endpoints add to the release.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BuildsMeta {
    #[serde(default)]
    computed_at: Option<String>,
    #[serde(default)]
    scope: Option<BuildScope>,
    #[serde(default)]
    count: Option<BuildCount>,
    #[serde(default)]
    names: BTreeMap<String, String>,
}

impl BuildsMeta {
    pub(crate) fn into_god_builds(self, data: GodBuilds) -> GodRecentBuilds {
        GodRecentBuilds {
            god: data.god,
            builds: data.builds,
            computed_at: self.computed_at,
            scope: self.scope,
            count: self.count,
            names: self.names,
        }
    }

    pub(crate) fn into_list(self, gods: Vec<GodBuilds>) -> RecentBuildsList {
        RecentBuildsList {
            gods,
            computed_at: self.computed_at,
            scope: self.scope,
            count: self.count,
            names: self.names,
        }
    }
}
