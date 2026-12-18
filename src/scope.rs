//! The scopes a request can be narrowed to: rank floor, role and time window.
//! Every stats endpoint shares them.

use serde::{Deserialize, Serialize};

/// A rank floor for stats. Each rank includes all higher ranks; the API has
/// no data below Obsidian.
///
/// ```
/// assert_eq!(smitebrain_api::Rank::Master.as_str(), "master");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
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
