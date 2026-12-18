//! One god's results by rank: per exclusive SR band and per rank floor.
//! `GET /v1/stats/gods/{god}/ranks` returns them.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{Rank, RoleFilter, StatsSample, StatsWindow};

/// Optional filters for
/// [`Client::god_rank_stats`](crate::Client::god_rank_stats).
///
/// Every field is optional. A field left as `None` is not sent, so the API's
/// own default applies.
///
/// ```
/// use smitebrain_api::{GodRankStatsOptions, Role, StatsWindow};
///
/// let options = GodRankStatsOptions::new()
///     .role(Role::Jungle)
///     .window(StatsWindow::Days30);
/// assert_eq!(options.window, Some(StatsWindow::Days30));
/// assert_eq!(options.release, None);
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct GodRankStatsOptions {
    /// Count only games played in this role, or in the god's main role. The
    /// API default is all roles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<RoleFilter>,
    /// The time window. The API default is the current patch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<StatsWindow>,
    /// Pin the request to this release ID, as read from the manifest, so
    /// that several requests return one consistent data set. Unpinned, the
    /// API answers from its current release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<String>,
}

impl GodRankStatsOptions {
    /// No filters: the API's defaults apply.
    pub fn new() -> Self {
        Self::default()
    }

    /// Count only games played in this role. Pass a
    /// [`Role`](crate::Role), or [`RoleFilter::Main`] for the god's most
    /// played role.
    pub fn role(mut self, role: impl Into<RoleFilter>) -> Self {
        self.role = Some(role.into());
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

/// One god's results by rank, as returned by
/// `GET /v1/stats/gods/{god}/ranks`.
///
/// `bands` splits the god's games into SR ranges that do not overlap, so it
/// shows how the god performs at each level of play. `floors` gives the same
/// games as the rank floors the other stats endpoints filter by, where each
/// floor includes every higher rank.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct GodRankStats {
    /// God ID of the god that answered, such as `"god_18"`.
    pub god: String,
    /// The god's results in each exclusive SR band, lowest band first.
    #[serde(default)]
    pub bands: Vec<RankBandStats>,
    /// The win rate in the Demigod-and-above band minus the win rate in the
    /// Obsidian-only band, from -1 to 1: positive when the god does better
    /// at higher ranks. `None` if either band has no win rate or fewer than
    /// 50 games.
    #[serde(default)]
    pub band_delta: Option<f64>,
    /// The god's results at each rank floor, lowest floor first.
    #[serde(default)]
    pub floors: Vec<RankFloorStats>,
    /// When these stats were computed, as an RFC 3339 timestamp.
    #[serde(default)]
    pub computed_at: Option<String>,
    /// The whole cohort at each rank floor.
    #[serde(default)]
    pub sample: Option<RankFloorSamples>,
    /// Display names of the god IDs in this response, keyed by ID.
    #[serde(default)]
    pub names: BTreeMap<String, String>,
}

/// An exclusive SR band: a range of SR that overlaps no other band.
///
/// ```
/// assert_eq!(smitebrain_api::RankBand::DemigodPlus.as_str(), "demigod-plus");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum RankBand {
    /// Obsidian, below Master.
    ObsidianOnly,
    /// Master, below Demigod.
    MasterOnly,
    /// Demigod and everything above it, Deity included.
    DemigodPlus,
    /// A band this version of the crate does not know, as the API sent it.
    #[serde(untagged)]
    Unknown(String),
}

impl RankBand {
    /// The value the API uses for this band, such as `"master-only"`.
    pub fn as_str(&self) -> &str {
        match self {
            Self::ObsidianOnly => "obsidian-only",
            Self::MasterOnly => "master-only",
            Self::DemigodPlus => "demigod-plus",
            Self::Unknown(band) => band,
        }
    }
}

/// A god's results in one exclusive SR band.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct RankBandStats {
    /// Which band this is.
    pub band: RankBand,
    /// Lowest SR in the band.
    pub min_sr: u32,
    /// Highest SR in the band. `None` for the top band, which has no upper
    /// limit.
    #[serde(default)]
    pub max_sr: Option<u32>,
    /// Player-games in the band.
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

/// A god's results at one rank floor, which includes every higher rank.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct RankFloorStats {
    /// The rank floor.
    pub rank: RankFloor,
    /// Player-games at this rank and above.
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
    /// Estimated share of matches at this floor in which a qualifying player
    /// picked the god, from 0 to 1.
    #[serde(default)]
    pub pick_rate: Option<f64>,
}

/// A rank floor, as stats responses name it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct RankFloor {
    /// Rank ID, such as `"master"`: the value [`Rank::as_str`] gives for the
    /// ranks this crate knows.
    pub id: String,
    /// Lowest SR included.
    pub min_sr: u32,
}

/// The whole cohort at each rank floor: every god's games, not only the
/// queried god's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct RankFloorSamples {
    /// Obsidian and above.
    pub obsidian: StatsSample,
    /// Master and above.
    pub master: StatsSample,
    /// Demigod and above.
    pub demigod: StatsSample,
}

impl RankFloorSamples {
    /// The cohort at `rank` and above.
    pub fn for_rank(&self, rank: Rank) -> &StatsSample {
        match rank {
            Rank::Obsidian => &self.obsidian,
            Rank::Master => &self.master,
            Rank::Demigod => &self.demigod,
        }
    }
}

/// The `data` of `GET /v1/stats/gods/{god}/ranks`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GodRankStatsData {
    god: String,
    #[serde(default)]
    bands: Vec<RankBandStats>,
    #[serde(default)]
    band_delta: Option<f64>,
    #[serde(default)]
    floors: Vec<RankFloorStats>,
}

/// The part of `meta` that `GET /v1/stats/gods/{god}/ranks` adds to the
/// release.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GodRankStatsMeta {
    #[serde(default)]
    computed_at: Option<String>,
    #[serde(default)]
    sample: Option<RankFloorSamples>,
    #[serde(default)]
    names: BTreeMap<String, String>,
}

impl GodRankStatsMeta {
    pub(crate) fn into_stats(self, data: GodRankStatsData) -> GodRankStats {
        GodRankStats {
            god: data.god,
            bands: data.bands,
            band_delta: data.band_delta,
            floors: data.floors,
            computed_at: self.computed_at,
            sample: self.sample,
            names: self.names,
        }
    }
}
