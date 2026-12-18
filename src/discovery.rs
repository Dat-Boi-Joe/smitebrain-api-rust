//! Discovery data: the API home and the API catalogue.

use serde::{Deserialize, Serialize};

/// Options for [`Client::home`](crate::Client::home).
///
/// Every field is optional. A field left as `None` is not sent, so the API's
/// own default applies.
///
/// ```
/// use smitebrain_api::HomeOptions;
///
/// let options = HomeOptions::new().release("r1797556484-e85ff0bde96f4bb4");
/// assert_eq!(options.release.as_deref(), Some("r1797556484-e85ff0bde96f4bb4"));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct HomeOptions {
    /// Pin the request to this release ID, as read from the manifest.
    /// Unpinned, the API answers from its current release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<String>,
}

impl HomeOptions {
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

/// The API home, as returned by `GET /`: what the API is and where its
/// documentation lives.
///
/// ```no_run
/// # async fn run() -> Result<(), smitebrain_api::Error> {
/// use smitebrain_api::{Client, HomeOptions};
///
/// let home = Client::new().home(HomeOptions::default()).await?.data;
/// println!("{} ({}): {}", home.name, home.stability, home.start);
/// println!("docs at {}", home.links.docs);
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ApiHome {
    /// The API's name, `"smitebrain API"` at the time of writing.
    pub name: String,
    /// API stability level, `"beta"` at the time of writing.
    pub stability: String,
    /// Where an agent should start reading.
    pub start: String,
    /// Where the API's documentation and endpoints live.
    pub links: HomeLinks,
}

/// The links the API home names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct HomeLinks {
    /// The manifest: the current release and the available scopes.
    pub manifest: String,
    /// The HTML API reference.
    pub docs: String,
    /// The Markdown quick start.
    pub quick_start: String,
    /// The OpenAPI JSON document.
    pub openapi: String,
    /// The plain-text guide for agents.
    pub llms: String,
    /// The MCP Streamable HTTP endpoint.
    pub mcp: String,
    /// The agent guide with REST and MCP examples.
    pub skill: String,
}
