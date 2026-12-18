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
//! This crate is not affiliated with SmiteBrain or Hi-Rez Studios. Stats are
//! licensed CC BY 4.0: credit "Stats by smitebrain" with a link to
//! <https://smitebrain.com>. Game names, text and art belong to Hi-Rez Studios.

mod client;
mod error;
mod god;
mod manifest;
mod response;
mod scope;
mod stats;

pub use client::{Client, ClientBuilder, DEFAULT_BASE_URL, DEFAULT_USER_AGENT};
pub use error::Error;
pub use god::{AttackRange, DamageType, God, GodStatus, GodsOptions, Resource};
pub use manifest::{
    BulkUrls, License, Manifest, RankScope, SampleSize, Scopes, VersionTag, Window,
};
pub use response::Response;
pub use scope::{Rank, Role, StatsWindow};
pub use stats::{
    GodRoleStats, GodStats, GodStatsList, GodStatsOptions, GodStatsSort, RowCount, StatAverages,
    StatsSample,
};
