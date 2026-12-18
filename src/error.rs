/// Anything that can go wrong while talking to the SmiteBrain API.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The request could not be sent or the response body could not be read.
    #[error("request to the SmiteBrain API failed: {0}")]
    Transport(#[source] reqwest::Error),

    /// The API answered with a non-success HTTP status.
    #[error("the SmiteBrain API answered with HTTP status {status}")]
    Status {
        /// The HTTP status code, such as `500`.
        status: u16,
    },

    /// The response arrived but was not the JSON this crate expects.
    #[error("could not decode the SmiteBrain API response: {0}")]
    Decode(#[source] reqwest::Error),
}
