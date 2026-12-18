//! Unofficial async Rust client for the [SmiteBrain API](https://api.smitebrain.com/docs).
//!
//! The API serves a read-only SMITE 2 catalogue and ranked Conquest stats and
//! needs no API key.
//!
//! ```no_run
//! # async fn run() -> Result<(), smitebrain_api::Error> {
//! let client = smitebrain_api::Client::new();
//! let manifest = client.manifest().await?;
//! println!("current release: {}", manifest.release);
//! let gods = client.gods(smitebrain_api::GodsOptions::default()).await?;
//! println!("{} gods", gods.data.len());
//! # Ok(())
//! # }
//! ```
//!
//! Every data method returns a [`Response`]: the typed data, the release it
//! was computed from, and the `ETag` and cache lifetime the API sent with it.
//!
//! To revalidate data you already hold, add
//! [`if_none_match`](Request::if_none_match) with its `ETag` before awaiting
//! any method. The result is then a [`Revalidated`]: fresh data, or a
//! not-modified outcome when nothing changed.
//!
//! ```no_run
//! # async fn run() -> Result<(), smitebrain_api::Error> {
//! use smitebrain_api::Revalidated;
//!
//! let client = smitebrain_api::Client::new();
//! let manifest = client.manifest().await?;
//! if let Some(etag) = manifest.etag.clone() {
//!     match client.manifest().if_none_match(etag).await? {
//!         Revalidated::Fresh(newer) => println!("new release {}", newer.release),
//!         Revalidated::NotModified(_) => println!("still {}", manifest.release),
//!     }
//! }
//! # Ok(())
//! # }
//! ```
//!
//! Every method fails with one [`Error`]: an [`ApiError`] when the API
//! answered with a non-success status (branch on its typed [`ErrorCode`]; a
//! 429 carries the `Retry-After` wait), or a transport or decode failure.
//!
//! Nothing is retried unless you ask: [`ClientBuilder::retry`] takes a
//! [`RetryPolicy`] that makes the client wait and send rate-limited and other
//! retryable requests again, up to a maximum number of attempts. A feedback
//! report ([`Client::feedback`]) is never retried, so it cannot be filed twice.
//!
//! ```
//! use smitebrain_api::{Client, RetryPolicy};
//!
//! let client = Client::builder().retry(RetryPolicy::new(3)).build();
//! ```
//!
//! This crate is not affiliated with SmiteBrain or Hi-Rez Studios. Stats are
//! licensed CC BY 4.0: credit "Stats by smitebrain" with a link to
//! <https://smitebrain.com>. Game names, text and art belong to Hi-Rez Studios.

mod aspect_stats;
mod client;
mod counter_picks;
mod discovery;
mod error;
mod feedback;
mod god;
mod god_details;
mod god_matchups;
mod god_profile;
mod god_ranks;
mod item;
mod item_stats;
mod manifest;
mod media;
mod recent_builds;
mod reference;
mod request;
mod response;
mod retry;
mod scope;
mod search;
mod stats;
mod trends;

pub use aspect_stats::{
    AspectStats, AspectStatsList, AspectStatsOptions, AspectStatsOrder, NoAspectStats,
};
pub use client::{Client, ClientBuilder, DEFAULT_BASE_URL, DEFAULT_USER_AGENT};
pub use counter_picks::{
    CounterPick, CounterPickList, CounterPickOpponent, CounterPickOptions, CounterPickOrder,
    CounterPickRecord, Opponents, OpponentsError,
};
pub use discovery::{
    ApiCatalog, ApiCatalogEntry, ApiCatalogLink, ApiCatalogRequest, ApiCatalogResponse,
    ApiCatalogRevalidated, ApiHome, ConditionalApiCatalogRequest, HomeLinks, HomeOptions,
};
pub use error::{
    ApiError, Error, ErrorCode, InvalidParam, InvalidParamReason, Suggestion, SuggestionType,
};
pub use feedback::{
    FeedbackCategory, FeedbackError, FeedbackField, FeedbackReceipt, FeedbackReport,
};
pub use god::{AttackRange, DamageType, God, GodStatus, GodsOptions, Resource};
pub use god_details::{
    BulkGodDetailsOptions, GodAspectStats, GodCoreItemStats, GodDetail, GodDetailCounts,
    GodDetailsList, GodItemStats, GodStarterStats, GodStatsDetail, GodStatsDetailOptions,
    MatchupStats, RoleFilter,
};
pub use god_matchups::{GodMatchups, GodMatchupsOptions, MatchupBaseline, MatchupOrder};
pub use god_profile::{
    Ability, AbilityCost, AbilityKind, AbilityScaling, AbilityValue, BaseStat, GodAspect,
    GodOptions, GodRatings, GodScaling, KitStat, Rating, ScalingTerm, Skin, SkinRecolor, StatPoint,
    XpThreshold,
};
pub use god_ranks::{
    GodRankStats, GodRankStatsOptions, RankBand, RankBandStats, RankFloorSamples, RankFloorStats,
};
pub use item::{
    Item, ItemDetail, ItemOptions, ItemShop, ItemStat, ItemStatus, ItemType, ItemsOptions,
    RequestedItem, StatUnit,
};
pub use item_stats::{
    ItemGodStats, ItemSlot, ItemSlotFilter, ItemSlotRank, ItemSlotStats, ItemStatsDetail,
    ItemStatsDetailOptions, ItemStatsKind, ItemStatsList, ItemStatsOptions, ItemStatsSort,
    ItemUsageStats,
};
pub use manifest::{
    BulkUrls, License, Manifest, RankScope, SampleSize, Scopes, VersionTag, Window,
};
pub use media::{ConditionalMediaRequest, Media, MediaRequest, MediaRevalidated};
pub use recent_builds::{
    BuildCount, BuildEquipment, BuildResult, BuildResultFilter, BuildScope, BuildSlot,
    BulkRecentBuildsOptions, GodBuilds, GodRecentBuilds, GodRecentBuildsOptions, RecentBuild,
    RecentBuildsList,
};
pub use reference::{LadderRank, Patch, PatchesOptions, RanksOptions, StatsRank};
pub use request::{ConditionalRequest, Request};
pub use response::{NotModified, Response, Revalidated};
pub use retry::RetryPolicy;
pub use scope::{Rank, RankFloor, Role, StatsWindow, WindowScope};
pub use search::{
    MatchedOn, NameEntry, NamesOptions, SearchMatch, SearchNote, SearchNoteCode, SearchOptions,
    SearchResults, SearchType,
};
pub use stats::{
    GodRoleStats, GodStats, GodStatsList, GodStatsOptions, GodStatsSort, RowCount, StatAverages,
    StatsSample,
};
pub use trends::{
    PatchTrend, PatchTrendRecord, PatchTrends, PatchTrendsOptions, PatchTrendsOrder,
    PatchTrendsScope, RankTrend, RankTrends, RankTrendsOptions, RankTrendsOrder, RankTrendsScope,
};
