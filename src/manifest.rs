use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};

/// The API manifest returned by `GET /v1`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Manifest {
    /// API stability level, `"beta"` at the time of writing.
    pub stability: String,
    /// ID of the data release every other response is computed from.
    pub release: String,
    /// Patch the god and item catalogue describes.
    pub catalogue_patch: String,
    /// Content version of the catalogue.
    pub catalogue: VersionTag,
    /// Patch the `current-patch` window refers to.
    pub current_patch: String,
    /// When the stats were last recomputed, as an RFC 3339 timestamp.
    pub stats_computed_at: String,
    /// Content version of the recent-builds data.
    pub recent_builds: VersionTag,
    /// The ranks, roles and time windows stats can be scoped to.
    pub scopes: Scopes,
    /// URLs of the bulk downloads for this release.
    pub bulk: BulkUrls,
    /// Documentation and related links, keyed by name.
    #[serde(default)]
    pub links: BTreeMap<String, String>,
    /// Free-text notes about the data.
    #[serde(default)]
    pub notes: Vec<String>,
    /// Licence terms for the data.
    pub license: License,
}

/// An opaque content version; it changes when the content does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct VersionTag {
    pub version: String,
}

/// What stats can be scoped to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Scopes {
    /// Rank floors. Each rank includes all higher ranks.
    pub ranks: Vec<RankScope>,
    /// Role IDs, such as `"jungle"`.
    pub roles: Vec<String>,
    /// Sample sizes, keyed by window ID and then by rank ID. A window whose
    /// stats are still pending has none and is left out.
    #[serde(default, deserialize_with = "published_samples")]
    pub samples: BTreeMap<String, BTreeMap<String, SampleSize>>,
    /// Time windows stats are available for.
    pub windows: Vec<Window>,
}

/// Read the samples without the windows the API sends as `null`, which it
/// does while a window is pending.
fn published_samples<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<BTreeMap<String, BTreeMap<String, SampleSize>>, D::Error> {
    let samples = BTreeMap::<String, Option<_>>::deserialize(deserializer)?;
    Ok(samples
        .into_iter()
        .filter_map(|(window, sizes)| Some((window, sizes?)))
        .collect())
}

/// A rank floor stats can be filtered to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct RankScope {
    /// Rank ID, such as `"master"`.
    pub id: String,
    /// Lowest SR included.
    pub min_sr: u32,
    /// Display label, such as `"Master and above"`.
    pub label: String,
}

/// How much data backs a window at a rank.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SampleSize {
    pub matches: u64,
    pub games: u64,
}

/// A time window stats are available for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Window {
    /// Window ID: `"current-patch"`, `"previous-patch"`, a patch ID such as
    /// `"ob50"`, or a rolling window such as `"7d"`.
    pub id: String,
    /// The patch this window covers; absent for rolling windows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub patch: Option<String>,
    /// Display name of the patch; absent for rolling windows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Availability, `"ready"` when stats can be queried.
    pub status: String,
    /// Start of the window, as an RFC 3339 timestamp.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starts_at: Option<String>,
    /// End of the window, as an RFC 3339 timestamp.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends_at: Option<String>,
    /// Content version of the window's stats.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

/// URLs of the bulk downloads for the current release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct BulkUrls {
    /// The full god catalogue.
    pub gods: String,
    /// The full item catalogue.
    pub items: String,
    /// God detail stats, keyed by rank ID and then by role ID (or `"all"`).
    #[serde(default)]
    pub god_details: BTreeMap<String, BTreeMap<String, String>>,
    /// Recent builds, keyed by rank ID.
    #[serde(default)]
    pub recent_builds: BTreeMap<String, String>,
}

/// Licence terms for the data the API serves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct License {
    /// Terms for the stats, including how to credit them.
    pub stats: String,
    /// The credit line to show, such as `"Stats by smitebrain"`.
    pub attribution: String,
    /// Ownership notice for game names, text and art.
    pub game_content: String,
}
