//! Catalogue search (`GET /v1/search`) and the name index (`GET /v1/names`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{RowCount, SuggestionType};

/// A kind of catalogue record that [`Client::search`](crate::Client::search)
/// can be limited to.
///
/// These are the same kinds a result reports as a [`SuggestionType`].
///
/// ```
/// assert_eq!(smitebrain_api::SearchType::GodItem.as_str(), "god-item");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum SearchType {
    /// Gods.
    God,
    /// Ordinary shop items only: not starters, relics, curios, consumables
    /// or god items.
    Item,
    /// Starter items.
    Starter,
    /// Relics.
    Relic,
    /// Curios.
    Curio,
    /// Consumables.
    Consumable,
    /// Items that belong to one god (`"god-item"` in the API).
    GodItem,
    /// Gods' aspects.
    Aspect,
}

impl SearchType {
    /// The value the API uses for this kind, such as `"god-item"`.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::God => "god",
            Self::Item => "item",
            Self::Starter => "starter",
            Self::Relic => "relic",
            Self::Curio => "curio",
            Self::Consumable => "consumable",
            Self::GodItem => "god-item",
            Self::Aspect => "aspect",
        }
    }
}

/// Optional filters for [`Client::search`](crate::Client::search).
///
/// Every field is optional. A field left as `None` is not sent, so the API's
/// own default applies.
///
/// ```
/// use smitebrain_api::{SearchOptions, SearchType};
///
/// let options = SearchOptions::new()
///     .types([SearchType::Item, SearchType::Relic])
///     .limit(5);
/// assert_eq!(options.types, Some(vec![SearchType::Item, SearchType::Relic]));
/// assert_eq!(options.limit, Some(5));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SearchOptions {
    /// Return only records of these kinds. The API default is every kind.
    /// An empty list is not sent, so it also means every kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub types: Option<Vec<SearchType>>,
    /// Return at most this many matches, from 1 to 500. The API default is
    /// 20.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// Pin the request to this release ID, as read from the manifest, so
    /// that several requests return one consistent data set. Unpinned, the
    /// API answers from its current release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<String>,
}

impl SearchOptions {
    /// No filters: the API's defaults apply.
    pub fn new() -> Self {
        Self::default()
    }

    /// Return only records of these kinds.
    pub fn types(mut self, types: impl IntoIterator<Item = SearchType>) -> Self {
        self.types = Some(types.into_iter().collect());
        self
    }

    /// Return at most this many matches, from 1 to 500.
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

/// What a catalogue search found, as returned by `GET /v1/search`.
///
/// A search that matches nothing is not an error: `matches` is empty and
/// `notes` says why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SearchResults {
    /// The matches, best first: names before effect text.
    pub matches: Vec<SearchMatch>,
    /// How many records matched and how many were returned.
    #[serde(default)]
    pub count: Option<RowCount>,
    /// Display names of the IDs in this response, keyed by ID.
    #[serde(default)]
    pub names: BTreeMap<String, String>,
    /// Guidance from the API, sent when the search found nothing.
    #[serde(default)]
    pub notes: Vec<SearchNote>,
}

/// One catalogue record a search found, and what matched the query.
///
/// ```no_run
/// # async fn run() -> Result<(), smitebrain_api::Error> {
/// use smitebrain_api::{Client, SearchOptions, SuggestionType};
///
/// let results = Client::new().search("thor", SearchOptions::default()).await?.data;
/// for found in &results.matches {
///     match found.kind {
///         SuggestionType::God => println!("god {} ({})", found.name, found.id),
///         SuggestionType::Aspect => println!("aspect {} of {:?}", found.name, found.god),
///         _ => println!("item {} ({})", found.name, found.id),
///     }
/// }
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct SearchMatch {
    /// The record's ID, such as `"god_18"`, `"item_2"` or `"aspect_1"`.
    pub id: String,
    /// The record's current URL slug, such as `"achilles"`.
    pub slug: String,
    /// The record's display name.
    pub name: String,
    /// What kind of record it is: a god, an aspect, or a kind of item. The
    /// API calls this field `type`.
    #[serde(rename = "type")]
    pub kind: SuggestionType,
    /// How the search found this record.
    pub matched_on: MatchedOn,
    /// For an aspect, the ID of the god it belongs to, when known.
    #[serde(default)]
    pub god: Option<String>,
    /// Shop tier of an item. `None` for gods and aspects, and for an item
    /// the shop assigns no tier.
    #[serde(default)]
    pub tier: Option<u32>,
    /// The base item's ID when this item is an upgrade of another.
    #[serde(default)]
    pub upgrade_of: Option<String>,
    /// The tooltip, keyword or stat text that matched, for a record found
    /// by its effect.
    #[serde(default)]
    pub excerpt: Option<String>,
}

/// How a search found a [`SearchMatch`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum MatchedOn {
    /// The query matched the record's name, slug or ID.
    Name,
    /// The query matched tooltip, keyword or stat text.
    Effect,
    /// Nothing matched as typed; the query is close to the name's spelling.
    Spelling,
    /// Nothing matched as typed; the query is the name's initials.
    Initials,
    /// A way this version of the crate does not know, as the API sent it.
    #[serde(untagged)]
    Unknown(String),
}

/// Guidance the API attaches to a search, such as why it found nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SearchNote {
    /// What the note is about.
    pub code: SearchNoteCode,
    /// The explanation or next step, as text for people.
    pub message: String,
}

/// What a [`SearchNote`] is about.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum SearchNoteCode {
    /// Nothing matched the query (`"no_rows"` in the API).
    NoRows,
    /// A code this version of the crate does not know, as the API sent it.
    #[serde(untagged)]
    Unknown(String),
}

/// Optional settings for [`Client::names`](crate::Client::names).
///
/// ```
/// use smitebrain_api::NamesOptions;
///
/// let options = NamesOptions::new().release("r1797556484-e85ff0bde96f4bb4");
/// assert_eq!(options.release.as_deref(), Some("r1797556484-e85ff0bde96f4bb4"));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct NamesOptions {
    /// Pin the request to this release ID, as read from the manifest, so
    /// that several requests return one consistent data set. Unpinned, the
    /// API answers from its current release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<String>,
}

impl NamesOptions {
    /// No pin: the API answers from its current release.
    pub fn new() -> Self {
        Self::default()
    }

    /// Pin the request to this release ID, as read from the manifest.
    pub fn release(mut self, release: impl Into<String>) -> Self {
        self.release = Some(release.into());
        self
    }
}

/// One row of the name index returned by `GET /v1/names`: a catalogue
/// record's ID, kind, slug and display name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct NameEntry {
    /// The record's ID, such as `"god_18"`, `"item_2"` or `"aspect_1"`.
    pub id: String,
    /// The record's current URL slug, such as `"achilles"`.
    pub slug: String,
    /// The record's display name.
    pub name: String,
    /// What kind of record it is: a god, an aspect, or a kind of item. The
    /// API calls this field `type`.
    #[serde(rename = "type")]
    pub kind: SuggestionType,
    /// For an aspect, the ID of the god it belongs to, when known.
    #[serde(default)]
    pub god: Option<String>,
}

/// The part of `meta` that `GET /v1/search` adds to the release.
#[derive(Deserialize)]
pub(crate) struct SearchMeta {
    #[serde(default)]
    count: Option<RowCount>,
    #[serde(default)]
    names: BTreeMap<String, String>,
    #[serde(default)]
    notes: Vec<SearchNote>,
}

impl SearchMeta {
    pub(crate) fn into_results(self, matches: Vec<SearchMatch>) -> SearchResults {
        SearchResults {
            matches,
            count: self.count,
            names: self.names,
            notes: self.notes,
        }
    }
}
