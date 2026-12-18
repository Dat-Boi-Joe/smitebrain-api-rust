//! Reference data: the patch list and the ranked ladder.

use serde::{Deserialize, Serialize};

use crate::Rank;

/// Options for [`Client::patches`](crate::Client::patches).
///
/// Every field is optional. A field left as `None` is not sent, so the API's
/// own default applies.
///
/// ```
/// use smitebrain_api::PatchesOptions;
///
/// let options = PatchesOptions::new().release("r1797556484-e85ff0bde96f4bb4");
/// assert_eq!(options.release.as_deref(), Some("r1797556484-e85ff0bde96f4bb4"));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct PatchesOptions {
    /// Pin the request to this release ID, as read from the manifest, so
    /// that several requests return one consistent data set. Unpinned, the
    /// API answers from its current release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<String>,
}

impl PatchesOptions {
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

/// A game patch, as returned by `GET /v1/patches`: its dates, and whether
/// the release holds stats and kept builds for it.
///
/// ```no_run
/// # async fn run() -> Result<(), smitebrain_api::Error> {
/// use smitebrain_api::{Client, PatchesOptions};
///
/// let patches = Client::new().patches(PatchesOptions::default()).await?.data;
/// for patch in patches.iter().filter(|patch| patch.stats_window) {
///     println!("{} ({}) has stats", patch.name, patch.id);
/// }
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Patch {
    /// Patch ID, such as `"ob50"`. Use this wherever the API takes a patch.
    pub id: String,
    /// Display name, such as `"Open Beta 50"`.
    pub name: String,
    /// UTC time the patch started, as the API wrote it (RFC 3339), such as
    /// `"2026-12-15T11:30:00Z"`.
    pub starts_at: String,
    /// UTC time the next patch started, or `None` if none is scheduled,
    /// which is the case for the live patch.
    #[serde(default)]
    pub ends_at: Option<String>,
    /// Whether stats for this patch are published in the release, so that
    /// the patch can be used as a stats window.
    pub stats_window: bool,
    /// Whether the release keeps recent builds for this patch.
    pub recent_builds: bool,
}

/// Options for [`Client::ranks`](crate::Client::ranks).
///
/// Every field is optional. A field left as `None` is not sent, so the API's
/// own default applies.
///
/// ```
/// use smitebrain_api::RanksOptions;
///
/// let options = RanksOptions::new().sr(4500);
/// assert_eq!(options.sr, Some(4500));
/// assert_eq!(options.release, None);
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct RanksOptions {
    /// Pin the request to this release ID, as read from the manifest, so
    /// that several requests return one consistent data set. Unpinned, the
    /// API answers from its current release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<String>,
    /// Return only the ladder ranks that contain this Skill Rating (SR).
    /// Unset, the API returns the whole ladder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sr: Option<u32>,
}

impl RanksOptions {
    /// No options: the API's defaults apply.
    pub fn new() -> Self {
        Self::default()
    }

    /// Pin the request to this release ID, as read from the manifest.
    pub fn release(mut self, release: impl Into<String>) -> Self {
        self.release = Some(release.into());
        self
    }

    /// Return only the ladder ranks that contain this Skill Rating (SR).
    pub fn sr(mut self, sr: u32) -> Self {
        self.sr = Some(sr);
        self
    }
}

/// One rank of the ranked ladder, as returned by `GET /v1/ranks`: a division
/// such as Gold 2, or an undivided tier such as Demigod.
///
/// This describes the game's ladder. It is not the rank floor a stats
/// request takes, which is [`Rank`]; [`stats_rank`](Self::stats_rank) links
/// the two.
///
/// ```no_run
/// # async fn run() -> Result<(), smitebrain_api::Error> {
/// use smitebrain_api::{Client, RanksOptions};
///
/// let ladder = Client::new().ranks(RanksOptions::default()).await?.data;
/// for rank in &ladder {
///     match rank.max_sr {
///         Some(max_sr) => println!("{}: {} to {} SR", rank.name, rank.min_sr, max_sr),
///         None => println!("{}: {} SR and up", rank.name, rank.min_sr),
///     }
/// }
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct LadderRank {
    /// Ladder rank ID, such as `"gold-2"` or `"demigod"`.
    pub id: String,
    /// Display name, such as `"Gold 2"`.
    pub name: String,
    /// The tier that contains this rank, such as `"gold"`.
    pub tier: String,
    /// Division number within the tier, or `None` for an undivided rank.
    #[serde(default)]
    pub division: Option<u32>,
    /// Position on the ladder counted from the lowest SR, starting at 1.
    pub order: u32,
    /// Lowest Skill Rating (SR) of this rank.
    pub min_sr: u32,
    /// Highest SR of this rank, or `None` if it has no upper bound.
    #[serde(default)]
    pub max_sr: Option<u32>,
    /// The lowest leaderboard place that still qualifies for a rank with
    /// such a rule, as Deity has, or `None` otherwise.
    #[serde(default)]
    pub top_players: Option<u32>,
    /// The narrowest stats rank floor that includes this ladder rank, or
    /// `None` below Obsidian, where the API has no stats.
    #[serde(default)]
    pub stats_rank: Option<StatsRank>,
    /// An explanation for ranks that overlap, where SR alone does not
    /// decide placement. Absent for the others.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// The stats rank floor that covers a [`LadderRank`].
///
/// ```
/// use smitebrain_api::{Rank, StatsRank};
///
/// assert_eq!(StatsRank::Master.rank(), Some(Rank::Master));
/// assert_eq!(StatsRank::Unknown("ascendant".to_owned()).rank(), None);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum StatsRank {
    /// Obsidian and above (3,800 SR).
    Obsidian,
    /// Master and above (4,400 SR).
    Master,
    /// Demigod and above (5,000 SR).
    Demigod,
    /// A rank floor this version of the crate does not know, as the API
    /// sent it.
    #[serde(untagged)]
    Unknown(String),
}

impl StatsRank {
    /// The [`Rank`] to pass to a stats request for this floor, or `None`
    /// for one this version of the crate does not know.
    pub fn rank(&self) -> Option<Rank> {
        match self {
            Self::Obsidian => Some(Rank::Obsidian),
            Self::Master => Some(Rank::Master),
            Self::Demigod => Some(Rank::Demigod),
            Self::Unknown(_) => None,
        }
    }
}
