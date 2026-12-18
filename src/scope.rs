//! The scopes a request can be narrowed to: rank floor, role and time window.
//! Every stats endpoint shares them. The module also holds the rank floor
//! and window that responses report back.

use serde::{Deserialize, Serialize};

/// A rank floor for stats. Each rank includes all higher ranks; the API has
/// no data below Obsidian.
///
/// ```
/// assert_eq!(smitebrain_api::Rank::Master.as_str(), "master");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum Rank {
    /// Obsidian and above (3,800 SR).
    Obsidian,
    /// Master and above (4,400 SR).
    Master,
    /// Demigod and above (5,000 SR).
    Demigod,
}

impl Rank {
    /// The value the API uses for this rank, such as `"master"`.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Obsidian => "obsidian",
            Self::Master => "master",
            Self::Demigod => "demigod",
        }
    }
}

/// A Conquest role.
///
/// The same type describes roles in responses and filters requests by role.
///
/// ```
/// assert_eq!(smitebrain_api::Role::Jungle.as_str(), "jungle");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum Role {
    /// The solo lane.
    Solo,
    /// The jungle.
    Jungle,
    /// The middle lane.
    Mid,
    /// The carry in the duo lane.
    Carry,
    /// The support in the duo lane.
    Support,
    /// A role this version of the crate does not know, as the API sent it.
    ///
    /// It exists so that responses naming a new role still decode. Do not
    /// build one to filter a request: it is sent as it is, and the API
    /// rejects roles it does not know.
    #[serde(untagged)]
    Unknown(String),
}

impl Role {
    /// The value the API uses for this role, such as `"jungle"`.
    pub fn as_str(&self) -> &str {
        match self {
            Self::Solo => "solo",
            Self::Jungle => "jungle",
            Self::Mid => "mid",
            Self::Carry => "carry",
            Self::Support => "support",
            Self::Unknown(role) => role,
        }
    }
}

/// The time window stats are computed over.
///
/// The manifest lists the windows and patch IDs the API currently serves.
///
/// ```
/// use smitebrain_api::StatsWindow;
///
/// assert_eq!(StatsWindow::Days30.as_str(), "30d");
/// assert_eq!(StatsWindow::Patch("ob49".to_owned()).as_str(), "ob49");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum StatsWindow {
    /// The patch that is live now.
    #[serde(rename = "current-patch")]
    CurrentPatch,
    /// The last completed patch.
    #[serde(rename = "previous-patch")]
    PreviousPatch,
    /// The last 7 days.
    #[serde(rename = "7d")]
    Days7,
    /// The last 14 days.
    #[serde(rename = "14d")]
    Days14,
    /// The last 30 days.
    #[serde(rename = "30d")]
    Days30,
    /// One patch, by its ID as the manifest lists it, such as `"ob49"`.
    #[serde(untagged)]
    Patch(String),
}

impl StatsWindow {
    /// The value the API uses for this window, such as `"current-patch"`,
    /// `"7d"` or a patch ID.
    pub fn as_str(&self) -> &str {
        match self {
            Self::CurrentPatch => "current-patch",
            Self::PreviousPatch => "previous-patch",
            Self::Days7 => "7d",
            Self::Days14 => "14d",
            Self::Days30 => "30d",
            Self::Patch(patch) => patch,
        }
    }
}

/// A rank floor, as stats and recent-builds responses name it: the rank and
/// every rank above it.
///
/// The manifest lists the floors with a display label, as
/// [`RankScope`](crate::RankScope).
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

/// The time window a response was computed over, with its dates and
/// patches.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct WindowScope {
    /// The window the request selected, as a request would name it. A
    /// window this version of the crate does not know decodes as
    /// [`StatsWindow::Patch`] and keeps its ID.
    pub id: StatsWindow,
    /// The patch the window selects, such as `"ob50"`. `None` for a window
    /// of days, which can span several patches.
    #[serde(default)]
    pub patch: Option<String>,
    /// The inclusive start of the window, as an RFC 3339 timestamp in UTC.
    pub starts_at: String,
    /// The exclusive end of the window, as an RFC 3339 timestamp in UTC.
    /// For a stats window that is still open, this is when the stats were
    /// computed. A recent-builds window ends at the publication cutoff or
    /// the end of the patch, whichever came first.
    pub ends_at: String,
    /// The IDs of the patches the window covers, oldest first.
    #[serde(default)]
    pub patches: Vec<String>,
}
