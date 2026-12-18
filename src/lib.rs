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
//! # Ok(())
//! # }
//! ```
//!
//! This crate is not affiliated with SmiteBrain or Hi-Rez Studios. Stats are
//! licensed CC BY 4.0: credit "Stats by smitebrain" with a link to
//! <https://smitebrain.com>. Game names, text and art belong to Hi-Rez Studios.

mod client;
mod error;
mod manifest;

pub use client::{Client, ClientBuilder, DEFAULT_BASE_URL};
pub use error::Error;
pub use manifest::{
    BulkUrls, License, Manifest, RankScope, SampleSize, Scopes, VersionTag, Window,
};
