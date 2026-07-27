//! Error types shared by the client and domain modules.

/// Everything that can go wrong when talking to, or interpreting data from,
/// a TacticalAPI `Situation` service.
#[derive(Debug, thiserror::Error)]
pub enum TacticalApiError {
    /// Transport-level failure (connect, TLS, etc). Only present when the
    /// `grpc` feature is enabled.
    #[cfg(feature = "grpc")]
    #[error("transport error: {0}")]
    Transport(#[from] tonic::transport::Error),

    /// The RPC completed, but gRPC returned a non-OK status.
    #[error("rpc failed: {0}")]
    Status(#[from] tonic::Status),

    /// The RPC completed with `Status::OK`, but the TacticalAPI-level
    /// `ResponseHeader.success` field was `false`.
    #[error("TacticalAPI reported failure: {0}")]
    ServerError(String),

    /// Failed to convert between a wire message and a `domain` type.
    #[error(transparent)]
    Conversion(#[from] ConversionError),
}

/// Failure converting between the raw `pb` wire types and the friendlier
/// `domain` types.
#[derive(Debug, thiserror::Error)]
pub enum ConversionError {
    /// A field that is `Required:` per the .proto documentation was absent.
    #[error("missing required field `{0}`")]
    MissingField(&'static str),

    /// A `oneof` was present but set to a variant this crate doesn't (yet)
    /// model, or wasn't set at all where one was expected.
    #[error("unexpected or unknown variant for `{0}`")]
    UnknownVariant(&'static str),

    /// A value was structurally present but semantically invalid (e.g. a
    /// `uuid_identity` string that isn't a valid UUID).
    #[error("invalid value for `{field}`: {reason}")]
    InvalidValue {
        field: &'static str,
        reason: String,
    },
}

/// Convenience alias used throughout the crate.
pub type Result<T, E = TacticalApiError> = std::result::Result<T, E>;
