//! Counter-picks: the best picks for a role against one to five named
//! opponents, as returned by `GET /v1/stats/matchups`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{GodRoleStats, MatchupStats, RowCount, StatsSample, StatsWindow};

/// The enemy gods to find picks against: at least one, at most
/// [`Opponents::MAX`].
///
/// The API accepts one to five opponents and rejects anything else, so this
/// type cannot hold another number: [`Opponents::new`] is the only way to
/// build one and fails for none or for more than five. Because
/// [`Client::counter_picks`](crate::Client::counter_picks) takes an
/// `Opponents`, a request outside the bound cannot be written, let alone
/// sent. Deserializing applies the same check.
///
/// Each opponent is a god ID (`"god_87"`), a slug or a name. Prefer IDs,
/// which never change.
///
/// ```
/// use smitebrain_api::{Opponents, OpponentsError};
///
/// let opponents = Opponents::new(["Thor", "Anubis", "Ymir"])?;
/// assert_eq!(opponents.as_slice(), ["Thor", "Anubis", "Ymir"]);
///
/// // From a list whose length is only known at run time, such as a draft.
/// let enemy_team: Vec<String> = Vec::new();
/// assert_eq!(Opponents::new(enemy_team), Err(OpponentsError::Empty));
/// assert_eq!(
///     Opponents::new(["a", "b", "c", "d", "e", "f"]),
///     Err(OpponentsError::TooMany { count: 6 })
/// );
/// # Ok::<(), OpponentsError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "Vec<String>", into = "Vec<String>")]
pub struct Opponents(Vec<String>);

impl Opponents {
    /// The most opponents the API accepts in one request.
    pub const MAX: usize = 5;

    /// One to five opponents, each a god ID, slug or name, kept in the order
    /// given.
    ///
    /// Fails with [`OpponentsError::Empty`] for no opponents, with
    /// [`OpponentsError::TooMany`] for more than [`Opponents::MAX`], and
    /// with [`OpponentsError::InvalidName`] for a name that is blank or
    /// holds a comma. The request separates opponents with commas, so such
    /// a name would be counted as no opponent or as several.
    ///
    /// ```
    /// use smitebrain_api::Opponents;
    ///
    /// let one = Opponents::new(["god_18"])?;
    /// let draft = vec!["Thor".to_owned(), "Morgan Le Fay".to_owned()];
    /// let two = Opponents::new(draft)?;
    /// assert_eq!(two.as_slice().len(), 2);
    /// # Ok::<(), smitebrain_api::OpponentsError>(())
    /// ```
    pub fn new<I, S>(gods: I) -> Result<Self, OpponentsError>
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let gods: Vec<String> = gods.into_iter().map(Into::into).collect();
        if gods.is_empty() {
            return Err(OpponentsError::Empty);
        }
        if gods.len() > Self::MAX {
            return Err(OpponentsError::TooMany { count: gods.len() });
        }
        if let Some(name) = gods
            .iter()
            .find(|name| name.trim().is_empty() || name.contains(','))
        {
            return Err(OpponentsError::InvalidName { name: name.clone() });
        }
        Ok(Self(gods))
    }

    /// The opponents, in the order they were given.
    ///
    /// ```
    /// let opponents = smitebrain_api::Opponents::new(["Thor", "Ymir"])?;
    /// assert_eq!(opponents.as_slice(), ["Thor", "Ymir"]);
    /// # Ok::<(), smitebrain_api::OpponentsError>(())
    /// ```
    pub fn as_slice(&self) -> &[String] {
        &self.0
    }

    /// The value of the `opponent` query parameter: the opponents separated
    /// by commas.
    pub(crate) fn to_query_value(&self) -> String {
        self.0.join(",")
    }
}

impl TryFrom<Vec<String>> for Opponents {
    type Error = OpponentsError;

    fn try_from(gods: Vec<String>) -> Result<Self, Self::Error> {
        Self::new(gods)
    }
}

impl From<Opponents> for Vec<String> {
    fn from(opponents: Opponents) -> Self {
        opponents.0
    }
}

/// Why a list of gods cannot be used as [`Opponents`].
///
/// ```
/// use smitebrain_api::{Opponents, OpponentsError};
///
/// let error = Opponents::new(["Thor", ""]).unwrap_err();
/// assert_eq!(error, OpponentsError::InvalidName { name: String::new() });
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, thiserror::Error)]
#[non_exhaustive]
pub enum OpponentsError {
    /// No opponent was named. The API needs at least one.
    #[error("no opponent was named, but the API needs at least one")]
    Empty,
    /// More than [`Opponents::MAX`] opponents were named.
    #[error("{count} opponents were named, but the API accepts at most 5")]
    TooMany {
        /// How many opponents were named.
        count: usize,
    },
    /// An opponent's name is blank or holds a comma, the character that
    /// separates opponents in the request.
    #[error("{name:?} cannot name an opponent: it is blank or holds a comma")]
    InvalidName {
        /// The name as it was given.
        name: String,
    },
}

/// The order `GET /v1/stats/matchups` ranks picks in.
///
/// ```
/// assert_eq!(smitebrain_api::CounterPickOrder::Delta.as_str(), "delta");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum CounterPickOrder {
    /// Highest lower bound of the matchup win rate first: the picks that
    /// most reliably win against the opponents. The API's default.
    Best,
    /// Largest gain over the pick's own win rate first: the picks that do
    /// better against these opponents than they usually do.
    Delta,
}

impl CounterPickOrder {
    /// The value the API uses for this order, such as `"best"`.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Best => "best",
            Self::Delta => "delta",
        }
    }
}

/// Optional filters for
/// [`Client::counter_picks`](crate::Client::counter_picks).
///
/// Every field is optional. A field left as `None` is not sent, so the API's
/// own default applies.
///
/// ```
/// use smitebrain_api::{CounterPickOptions, CounterPickOrder, StatsWindow};
///
/// let options = CounterPickOptions::new()
///     .window(StatsWindow::CurrentPatch)
///     .order(CounterPickOrder::Delta)
///     .min_games(50)
///     .limit(5);
/// assert_eq!(options.min_games, Some(50));
/// assert_eq!(options.release, None);
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct CounterPickOptions {
    /// The time window. The API default for this endpoint is the last 30
    /// days, not the current patch, because one patch gives few games per
    /// pair of gods.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<StatsWindow>,
    /// The order of the picks. The API default is best first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<CounterPickOrder>,
    /// Keep a pick only if it has at least this many games against each
    /// named opponent, from 0 to 100,000. The API default is 30. With 0, a
    /// pick can appear with games against only some of the opponents.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_games: Option<u32>,
    /// Return at most this many picks, from 1 to 500. The API default is
    /// every pick.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// Pin the request to this release ID, as read from the manifest, so
    /// that several requests return one consistent data set. Unpinned, the
    /// API answers from its current release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<String>,
}

impl CounterPickOptions {
    /// No filters: the API's defaults apply.
    pub fn new() -> Self {
        Self::default()
    }

    /// Use this time window.
    pub fn window(mut self, window: StatsWindow) -> Self {
        self.window = Some(window);
        self
    }

    /// Rank the picks in this order.
    pub fn order(mut self, order: CounterPickOrder) -> Self {
        self.order = Some(order);
        self
    }

    /// Keep a pick only if it has at least this many games against each
    /// named opponent, from 0 to 100,000.
    pub fn min_games(mut self, min_games: u32) -> Self {
        self.min_games = Some(min_games);
        self
    }

    /// Return at most this many picks, from 1 to 500.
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

/// The picks for one role against the named opponents, as returned by
/// `GET /v1/stats/matchups`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct CounterPickList {
    /// The picks, in the requested order: best first by default.
    pub picks: Vec<CounterPick>,
    /// Each named opponent once, as the API resolved it, with the roles it
    /// is played in most.
    #[serde(default)]
    pub opponents: Vec<CounterPickOpponent>,
    /// When these stats were computed, as an RFC 3339 timestamp.
    #[serde(default)]
    pub computed_at: Option<String>,
    /// The whole cohort the picks are drawn from: every game in the picked
    /// role, whoever the opponents were.
    #[serde(default)]
    pub sample: Option<StatsSample>,
    /// How many picks passed the filters and how many were returned.
    #[serde(default)]
    pub count: Option<RowCount>,
    /// Display names of the god IDs in this response, keyed by ID.
    #[serde(default)]
    pub names: BTreeMap<String, String>,
}

/// One god to pick against the named opponents.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct CounterPick {
    /// God ID of the pick, such as `"god_76"`.
    pub god: String,
    /// The pick's player-games in the role, against any opponent.
    pub games: u64,
    /// How many of those games were won.
    pub wins: u64,
    /// The pick's own win rate in the role, from 0 to 1: the baseline its
    /// matchups are compared with. `None` with no games.
    #[serde(default)]
    pub win_rate: Option<f64>,
    /// Lower end of that win rate's 95% Wilson interval. `None` with no
    /// games.
    #[serde(default)]
    pub win_rate_lower_bound: Option<f64>,
    /// Upper end of that win rate's 95% Wilson interval. `None` with no
    /// games.
    #[serde(default)]
    pub win_rate_upper_bound: Option<f64>,
    /// The figures the pick is ranked by: its record in the matchup with
    /// the fewest games among the named opponents. Read the win rate and
    /// sample size of a pick here.
    pub against: CounterPickRecord,
    /// The pick's record against each named opponent it has games against.
    /// The API fills in no `opponent_role` here.
    #[serde(default)]
    pub matchups: Vec<MatchupStats>,
}

/// A pick's record against the named opponents: the matchup with the fewest
/// games among them, so with one opponent simply that matchup.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct CounterPickRecord {
    /// Player-games in that matchup: the sample size behind the win rate.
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
    /// The matchup's win rate minus the pick's own win rate, from -1 to 1:
    /// positive when the pick does better against these opponents than it
    /// usually does.
    #[serde(default)]
    pub delta: Option<f64>,
}

/// One of the named opponents, as the API resolved it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct CounterPickOpponent {
    /// God ID of the opponent, such as `"god_18"`, whatever ID, slug or name
    /// the request used.
    pub god: String,
    /// The opponent's results in the roles it is played in most, most played
    /// first: at most two.
    #[serde(default)]
    pub roles: Vec<GodRoleStats>,
}

/// The part of `meta` that `GET /v1/stats/matchups` adds to the release.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CounterPickMeta {
    #[serde(default)]
    opponents: Vec<CounterPickOpponent>,
    #[serde(default)]
    computed_at: Option<String>,
    #[serde(default)]
    sample: Option<StatsSample>,
    #[serde(default)]
    count: Option<RowCount>,
    #[serde(default)]
    names: BTreeMap<String, String>,
}

impl CounterPickMeta {
    pub(crate) fn into_list(self, picks: Vec<CounterPick>) -> CounterPickList {
        CounterPickList {
            picks,
            opponents: self.opponents,
            computed_at: self.computed_at,
            sample: self.sample,
            count: self.count,
            names: self.names,
        }
    }
}
