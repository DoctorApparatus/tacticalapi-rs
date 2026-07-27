//! Conversions to/from `pb::Identity`, and the [`ReporterContext`] trait that
//! every `AddOrUpdateSituationObjects` / `DeleteSituationObjects` call needs
//! (per the .proto docs, `reporter` and `reporting_time` are required on
//! every update).

use crate::pb;
use uuid::Uuid;

/// Converts a Rust-native identifier into a `pb::Identity`.
///
/// The wire `Identity` is a `oneof` - only one representation is active at a
/// time. This trait exists so callers can hand a `Uuid`, a `String`, or a raw
/// integer to client methods without manually constructing the oneof.
pub trait IntoIdentity {
    fn into_identity(self) -> pb::Identity;
}

impl IntoIdentity for Uuid {
    fn into_identity(self) -> pb::Identity {
        pb::Identity {
            r#type: Some(pb::identity::Type::UuidIdentity(self.to_string())),
        }
    }
}

impl IntoIdentity for String {
    fn into_identity(self) -> pb::Identity {
        pb::Identity {
            r#type: Some(pb::identity::Type::StringIdentity(self)),
        }
    }
}

impl IntoIdentity for &str {
    fn into_identity(self) -> pb::Identity {
        self.to_owned().into_identity()
    }
}

/// Per the .proto comments, the int32/int64 identity variants are reserved
/// for internal/low-bandwidth use and are "not for external use to create new
/// objects" - still supported here since a gateway service may need it, but
/// deliberately a distinct, explicitly-named constructor rather than a bare
/// `From<i32>` so it isn't reached for by accident.
pub fn low_bandwidth_identity_i32(value: i32) -> pb::Identity {
    pb::Identity {
        r#type: Some(pb::identity::Type::Int32Identity(value)),
    }
}

/// See [`low_bandwidth_identity_i32`].
pub fn low_bandwidth_identity_i64(value: i64) -> pb::Identity {
    pb::Identity {
        r#type: Some(pb::identity::Type::Int64Identity(value)),
    }
}

/// Supplies the `reporter` identity and `reporting_time` that every mutating
/// TacticalAPI call requires, so call sites don't have to thread both through
/// by hand.
///
/// Implement this per reporting source - e.g. one per Rust microservice
/// (`apparatus-vision`, `apparatus-neural`, a drone-tracking bridge, ...) so
/// every situation object it writes carries a consistent, attributable
/// `reporter` identity.
pub trait ReporterContext: Send + Sync {
    /// The identity attributed to updates made through this context.
    fn reporter_identity(&self) -> pb::Identity;

    /// The reporting timestamp for a new update. Defaults to "now" (UTC).
    ///
    /// Per the .proto docs: for genuinely new changes use the current UTC
    /// time; when re-sending an update where nothing actually changed, reuse
    /// the previous timestamp instead of overriding this default.
    fn reporting_time(&self) -> prost_types::Timestamp {
        let now = chrono::Utc::now();
        prost_types::Timestamp {
            seconds: now.timestamp(),
            nanos: now.timestamp_subsec_nanos() as i32,
        }
    }
}

/// A [`ReporterContext`] that always reports under a fixed identity.
///
/// This is the "use `TacticalAPI` if in doubt" default the reference C#
/// client falls back to.
#[derive(Debug, Clone)]
pub struct StaticReporter {
    identity: pb::Identity,
}

impl StaticReporter {
    pub fn new(identity: impl IntoIdentity) -> Self {
        Self {
            identity: identity.into_identity(),
        }
    }

    /// The `"TacticalAPI"` fallback identity used throughout the reference
    /// test client when no more specific reporter is known.
    pub fn fallback() -> Self {
        Self::new("TacticalAPI")
    }
}

impl ReporterContext for StaticReporter {
    fn reporter_identity(&self) -> pb::Identity {
        self.identity.clone()
    }
}
