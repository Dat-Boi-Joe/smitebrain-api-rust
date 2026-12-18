//! Problem reports: `POST /v1/feedback`.

use serde::{Deserialize, Serialize};

/// The kind of problem a [`FeedbackReport`] is about.
///
/// ```
/// use smitebrain_api::FeedbackCategory;
///
/// assert_eq!(FeedbackCategory::WrongData.as_str(), "wrong_data");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum FeedbackCategory {
    /// Data the API returned is wrong.
    WrongData,
    /// Data the API should have is missing.
    MissingData,
    /// A request failed with an error.
    Error,
    /// The documentation is confusing or wrong.
    ConfusingDocs,
    /// A feature the API does not have yet.
    FeatureRequest,
    /// Anything else.
    Other,
}

impl FeedbackCategory {
    /// The value the API uses for this category, such as `"wrong_data"`.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::WrongData => "wrong_data",
            Self::MissingData => "missing_data",
            Self::Error => "error",
            Self::ConfusingDocs => "confusing_docs",
            Self::FeatureRequest => "feature_request",
            Self::Other => "other",
        }
    }
}

/// A report about the API, sent with
/// [`Client::feedback`](crate::Client::feedback).
///
/// A summary and a category are required; the rest is optional and is not
/// sent when left unset. The API's limits are checked before anything is
/// sent: the summary holds 1 to [`SUMMARY_MAX`](Self::SUMMARY_MAX)
/// characters, `tool` and `route` at most [`NAME_MAX`](Self::NAME_MAX), and
/// `details` at most [`DETAILS_MAX`](Self::DETAILS_MAX).
///
/// The report goes to the SmiteBrain operators. Leave credentials and
/// personal information out of it, `details` especially.
///
/// ```
/// use smitebrain_api::{FeedbackCategory, FeedbackReport};
///
/// let report = FeedbackReport::new(FeedbackCategory::WrongData, "Win rate looks too high")
///     .route("/v1/stats/gods")
///     .details("Asked for rank=master, role=jungle; got 71% for one god.");
/// assert_eq!(report.route.as_deref(), Some("/v1/stats/gods"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct FeedbackReport {
    /// What went wrong or was missing.
    pub summary: String,
    /// The kind of problem.
    pub category: FeedbackCategory,
    /// The MCP tool the report is about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    /// The REST route the report is about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<String>,
    /// What was sent and what came back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
}

impl FeedbackReport {
    /// The most characters a summary may hold.
    pub const SUMMARY_MAX: usize = 1000;
    /// The most characters `tool` and `route` may each hold.
    pub const NAME_MAX: usize = 100;
    /// The most characters `details` may hold.
    pub const DETAILS_MAX: usize = 2000;

    /// A report with the two required fields.
    pub fn new(category: FeedbackCategory, summary: impl Into<String>) -> Self {
        Self {
            summary: summary.into(),
            category,
            tool: None,
            route: None,
            details: None,
        }
    }

    /// Name the MCP tool the report is about.
    pub fn tool(mut self, tool: impl Into<String>) -> Self {
        self.tool = Some(tool.into());
        self
    }

    /// Name the REST route the report is about, such as `"/v1/gods"`.
    pub fn route(mut self, route: impl Into<String>) -> Self {
        self.route = Some(route.into());
        self
    }

    /// Say what was sent and what came back.
    pub fn details(mut self, details: impl Into<String>) -> Self {
        self.details = Some(details.into());
        self
    }

    /// Check the report against the API's limits.
    ///
    /// ```
    /// use smitebrain_api::{FeedbackCategory, FeedbackError, FeedbackReport};
    ///
    /// let report = FeedbackReport::new(FeedbackCategory::Other, "");
    /// assert_eq!(report.validate(), Err(FeedbackError::EmptySummary));
    /// ```
    pub fn validate(&self) -> Result<(), FeedbackError> {
        if self.summary.is_empty() {
            return Err(FeedbackError::EmptySummary);
        }
        check(FeedbackField::Summary, &self.summary, Self::SUMMARY_MAX)?;
        if let Some(tool) = &self.tool {
            check(FeedbackField::Tool, tool, Self::NAME_MAX)?;
        }
        if let Some(route) = &self.route {
            check(FeedbackField::Route, route, Self::NAME_MAX)?;
        }
        if let Some(details) = &self.details {
            check(FeedbackField::Details, details, Self::DETAILS_MAX)?;
        }
        Ok(())
    }
}

fn check(field: FeedbackField, value: &str, max: usize) -> Result<(), FeedbackError> {
    let length = value.chars().count();
    if length > max {
        return Err(FeedbackError::TooLong { field, max, length });
    }
    Ok(())
}

/// A field of a [`FeedbackReport`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum FeedbackField {
    /// The summary.
    Summary,
    /// The MCP tool name.
    Tool,
    /// The REST route.
    Route,
    /// The details.
    Details,
}

impl std::fmt::Display for FeedbackField {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Summary => "summary",
            Self::Tool => "tool",
            Self::Route => "route",
            Self::Details => "details",
        })
    }
}

/// Why a [`FeedbackReport`] was not sent: it breaks one of the API's
/// limits, which would only have come back as a 400.
///
/// ```
/// use smitebrain_api::{FeedbackCategory, FeedbackError, FeedbackField, FeedbackReport};
///
/// let report = FeedbackReport::new(FeedbackCategory::Other, "x".repeat(1001));
/// assert_eq!(
///     report.validate(),
///     Err(FeedbackError::TooLong { field: FeedbackField::Summary, max: 1000, length: 1001 }),
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, thiserror::Error)]
#[non_exhaustive]
pub enum FeedbackError {
    /// The summary is empty. It needs at least one character.
    #[error("the summary is empty, but the API needs at least one character")]
    EmptySummary,
    /// A field holds more characters than the API accepts.
    #[error("the {field} holds {length} characters, but the API accepts at most {max}")]
    TooLong {
        /// The field that is too long.
        field: FeedbackField,
        /// The most characters it may hold.
        max: usize,
        /// How many characters it holds.
        length: usize,
    },
}

/// The API's answer to a [`FeedbackReport`]: it was received.
///
/// ```no_run
/// # async fn run() -> Result<(), smitebrain_api::Error> {
/// use smitebrain_api::{Client, FeedbackCategory, FeedbackReport};
///
/// let report = FeedbackReport::new(FeedbackCategory::MissingData, "No data for patch ob51");
/// let receipt = Client::new().feedback(report).await?;
/// assert!(receipt.accepted);
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct FeedbackReceipt {
    /// Whether the report was accepted. The API sends `true`.
    pub accepted: bool,
    /// The response's `RateLimit-Policy` header, verbatim, or `None` if
    /// the server sent none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_limit_policy: Option<String>,
}

/// The `202` body, before the headers are added.
#[derive(Deserialize)]
pub(crate) struct ReceiptBody {
    pub(crate) accepted: bool,
}
