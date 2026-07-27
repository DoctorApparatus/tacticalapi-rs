//! Small shared building blocks reused by every `domain::*` object.
//!
//! Every read-side `DataProperty*` message is `{ creation_meta_data, content
//! }`; every write-side `Update*` message starts with the same three fields
//! `{ identity, reporter, reporting_time }`. Rather than repeating that
//! shape by hand for all ~20 situation object kinds, factor it out once here
//! and reuse it from each `domain::<kind>` module.

use crate::identity::{IntoIdentity, ReporterContext};
use crate::pb;

/// The creation/last-update provenance carried by every `DataProperty*` and
/// every full situation object.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Provenance {
    /// When the value was created or last updated.
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    /// Who created or last updated the value.
    pub creator: Option<pb::Identity>,
}

impl From<Option<pb::CreationMetaData>> for Provenance {
    fn from(meta: Option<pb::CreationMetaData>) -> Self {
        let Some(meta) = meta else {
            return Self::default();
        };
        Self {
            created_at: meta.creation_time.and_then(timestamp_to_chrono),
            creator: meta.creator_identity,
        }
    }
}

/// Converts a `prost_types::Timestamp` to a `chrono::DateTime<Utc>`,
/// discarding (rather than erroring on) out-of-range values - this is
/// provenance metadata, not something we want a read path to fail hard on.
pub fn timestamp_to_chrono(ts: prost_types::Timestamp) -> Option<chrono::DateTime<chrono::Utc>> {
    chrono::DateTime::from_timestamp(ts.seconds, ts.nanos.max(0) as u32)
}

/// Converts a `chrono::DateTime<Utc>` to a `prost_types::Timestamp`.
pub fn chrono_to_timestamp(dt: chrono::DateTime<chrono::Utc>) -> prost_types::Timestamp {
    prost_types::Timestamp {
        seconds: dt.timestamp(),
        nanos: dt.timestamp_subsec_nanos() as i32,
    }
}

/// Models the update semantics documented on every `Update*` message
/// precisely: per the .proto comments, a field can be left **untouched**
/// (omit the property from the request), explicitly **cleared** (send the
/// property with its `content` set to `None`), or **set** to a new value.
///
/// A bare `Option<T>` can't distinguish "don't touch" from "clear it", which
/// is exactly the mistake this type exists to prevent - collapsing that
/// distinction on a defense C2 system means an update meant to leave a
/// field alone can silently null it out instead.
#[derive(Debug, Clone, PartialEq)]
pub enum FieldUpdate<T> {
    /// Omit this property from the request entirely.
    Unchanged,
    /// Send this property with `content: None`.
    Clear,
    /// Send this property with `content: Some(value)`.
    Set(T),
}

// Written by hand rather than `#[derive(Default)]`: the derive macro adds a
// `T: Default` bound to the generated impl even though the `Unchanged`
// variant never needs one, which would force every domain type used inside
// a `FieldUpdate<T>` (e.g. `Location`) to implement `Default` for no reason.
impl<T> Default for FieldUpdate<T> {
    fn default() -> Self {
        FieldUpdate::Unchanged
    }
}

impl<T> FieldUpdate<T> {
    pub fn set(value: impl Into<T>) -> Self {
        FieldUpdate::Set(value.into())
    }

    /// `None` => omit the field; `Some(inner)` => send it, `inner` being the
    /// wire-level `content`.
    pub fn into_wire_content(self) -> Option<Option<T>> {
        match self {
            FieldUpdate::Unchanged => None,
            FieldUpdate::Clear => Some(None),
            FieldUpdate::Set(v) => Some(Some(v)),
        }
    }
}

impl<T> From<T> for FieldUpdate<T> {
    fn from(value: T) -> Self {
        FieldUpdate::Set(value)
    }
}

impl<T> FieldUpdate<T> {
    /// Transforms the `Set` payload, preserving `Unchanged`/`Clear` as-is.
    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> FieldUpdate<U> {
        match self {
            FieldUpdate::Unchanged => FieldUpdate::Unchanged,
            FieldUpdate::Clear => FieldUpdate::Clear,
            FieldUpdate::Set(v) => FieldUpdate::Set(f(v)),
        }
    }
}

/// Builds the `Option<pb::UpdateProperty*>` for the enum-content properties
/// (`UpdatePropertyReinforcement`, `UpdatePropertyUnitDesignation`, ...),
/// whose wire `content` is a plain `i32` enum value (not `Option<i32>` -
/// proto3 enum fields carry their own `_UNSPECIFIED = 0` for "not set").
///
/// `Clear` maps to the `0` / `*_UNSPECIFIED` variant, per the .proto comment
/// that unspecified enum values are "treated internal as null / not set".
pub fn enum_property<W>(update: FieldUpdate<i32>, wrap: impl Fn(i32) -> W) -> Option<W> {
    match update {
        FieldUpdate::Unchanged => None,
        FieldUpdate::Clear => Some(wrap(0)),
        FieldUpdate::Set(v) => Some(wrap(v)),
    }
}

/// Builds the corresponding `Option<pb::UpdateProperty*>` for a
/// [`FieldUpdate`], for the common shape `{ content: Option<T> }`. Covers
/// `UpdatePropertyString`, `UpdatePropertyInt`, `UpdatePropertyLocation`,
/// `UpdatePropertySymbolIdentifier`, `UpdatePropertyColor`, and the plain
/// `Update*Type` enum properties (reinforcement, unit designation, ...).
pub fn simple_property<T, W>(update: FieldUpdate<T>, wrap: impl Fn(Option<T>) -> W) -> Option<W> {
    update.into_wire_content().map(wrap)
}

/// As [`simple_property`], but for the `google.protobuf.Timestamp`-backed
/// properties, converting from `chrono` at the call site.
pub fn timestamp_property<W>(
    update: FieldUpdate<chrono::DateTime<chrono::Utc>>,
    wrap: impl Fn(Option<prost_types::Timestamp>) -> W,
) -> Option<W> {
    update
        .into_wire_content()
        .map(|inner| wrap(inner.map(chrono_to_timestamp)))
}

/// The `{ identity, reporter, reporting_time }` triple that starts every
/// `Update*` message.
///
/// Construct one per write and spread its fields into the generated
/// `Update*` struct - see `domain::symbol::Symbol::to_update` for the
/// pattern.
#[derive(Debug, Clone)]
pub struct UpdateEnvelope {
    pub identity: pb::Identity,
    pub reporter: pb::Identity,
    pub reporting_time: prost_types::Timestamp,
}

impl UpdateEnvelope {
    /// Builds a fresh envelope: `identity` for this object, reporter and
    /// timestamp sourced from `ctx`.
    pub fn new(identity: impl IntoIdentity, ctx: &dyn ReporterContext) -> Self {
        Self {
            identity: identity.into_identity(),
            reporter: ctx.reporter_identity(),
            reporting_time: ctx.reporting_time(),
        }
    }

    /// Builds an envelope that re-asserts a previous `reporting_time`
    /// verbatim, per the .proto guidance: reuse the prior timestamp when
    /// resending an update where nothing actually changed.
    pub fn unchanged(
        identity: impl IntoIdentity,
        ctx: &dyn ReporterContext,
        previous_reporting_time: prost_types::Timestamp,
    ) -> Self {
        Self {
            identity: identity.into_identity(),
            reporter: ctx.reporter_identity(),
            reporting_time: previous_reporting_time,
        }
    }
}
