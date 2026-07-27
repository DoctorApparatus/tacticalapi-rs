//! [`Symbol`] (read model) and [`SymbolUpdate`] (write model), covering the
//! most common situation object kind - a point/line/area symbol on the map,
//! e.g. a tracked drone.
//!
//! This module is the reference pattern for adding the other ten
//! `SituationObject` kinds (`ActionTask`, `ActionEvent`, `Route`, ...): a
//! read struct built with `TryFrom<pb::Foo>`, a write struct built with
//! `typed_builder` whose fields are [`FieldUpdate<T>`], and a `to_update`
//! method that assembles the `pb::UpdateFoo` using the `domain::property`
//! helpers.

use crate::domain::location::Location;
use crate::domain::property::{
    enum_property, simple_property, timestamp_property, FieldUpdate, Provenance, UpdateEnvelope,
};
use crate::error::ConversionError;
use crate::identity::{IntoIdentity, ReporterContext};
use crate::pb;
use chrono::{DateTime, Utc};
use typed_builder::TypedBuilder;

/// A symbol identifier for the APP6 / MIL-STD-2525 symbology standards.
///
/// Only the string-coded variant (APP6B / MIL2525C, a 15-character SIDC) is
/// modeled here; the numeric variants (APP6D/E, MIL2525D/E) are the less
/// common case - construct a `pb::SymbolIdentifier` directly for those.
#[derive(Debug, Clone, PartialEq)]
pub struct MilSymbolCode {
    pub catalog: pb::SymbolCatalog,
    /// The 15-character SIDC, e.g. `"SFGPEWTM--*****"` for a generic hostile
    /// ground unmanned aerial system.
    pub code: String,
}

impl MilSymbolCode {
    pub fn mil2525c(code: impl Into<String>) -> Self {
        Self {
            catalog: pb::SymbolCatalog::Mil2525C,
            code: code.into(),
        }
    }
}

impl From<MilSymbolCode> for pb::SymbolIdentifier {
    fn from(c: MilSymbolCode) -> Self {
        pb::SymbolIdentifier {
            symbol_catalog: c.catalog as i32,
            identifier: Some(pb::symbol_identifier::Identifier::StringIdentifier(c.code)),
        }
    }
}

impl TryFrom<pb::SymbolIdentifier> for MilSymbolCode {
    type Error = ConversionError;

    fn try_from(id: pb::SymbolIdentifier) -> Result<Self, Self::Error> {
        match id.identifier {
            Some(pb::symbol_identifier::Identifier::StringIdentifier(code)) => Ok(Self {
                catalog: pb::SymbolCatalog::try_from(id.symbol_catalog)
                    .unwrap_or(pb::SymbolCatalog::Unspecified),
                code,
            }),
            _ => Err(ConversionError::UnknownVariant(
                "SymbolIdentifier.identifier (numeric identifiers aren't modeled by MilSymbolCode)",
            )),
        }
    }
}

/// Read-model snapshot of a `Symbol` situation object, as returned by
/// `GetSituationObjects` / `SubscribeSituationObjectEvents`.
#[derive(Debug, Clone)]
pub struct Symbol {
    pub identity: pb::Identity,
    pub provenance: Provenance,
    pub name: Option<String>,
    pub additional_information: Option<String>,
    pub location: Option<Location>,
    pub symbol_identifier: Option<MilSymbolCode>,
    pub higher_formation: Option<String>,
    pub reinforcement: Option<pb::ReinforcementType>,
    pub start_time: Option<DateTime<Utc>>,
    pub end_time: Option<DateTime<Utc>>,
    pub equipment_type: Option<String>,
    pub quantity: Option<i32>,
    pub staff_comment: Option<String>,
    pub expiry_time: Option<DateTime<Utc>>,
}

impl TryFrom<pb::Symbol> for Symbol {
    type Error = ConversionError;

    fn try_from(s: pb::Symbol) -> Result<Self, Self::Error> {
        Ok(Self {
            identity: s
                .identity
                .ok_or(ConversionError::MissingField("Symbol.identity"))?,
            provenance: s.creation_meta_data.into(),
            name: s.name.and_then(|p| p.content),
            additional_information: s.additional_information.and_then(|p| p.content),
            location: s
                .location
                .and_then(|p| p.content)
                .map(Location::try_from)
                .transpose()?,
            symbol_identifier: s
                .symbol_identifier
                .and_then(|p| p.content)
                .map(MilSymbolCode::try_from)
                .transpose()?,
            higher_formation: s.higher_formation.and_then(|p| p.content),
            reinforcement: s
                .reinforcement
                .and_then(|p| pb::ReinforcementType::try_from(p.content).ok()),
            start_time: s
                .start_time
                .and_then(|p| p.content)
                .and_then(crate::domain::property::timestamp_to_chrono),
            end_time: s
                .end_time
                .and_then(|p| p.content)
                .and_then(crate::domain::property::timestamp_to_chrono),
            equipment_type: s.equipment_type.and_then(|p| p.content),
            quantity: s.quantity.and_then(|p| p.content),
            staff_comment: s.staff_comment.and_then(|p| p.content),
            expiry_time: s
                .expiry_time
                .and_then(|p| p.content)
                .and_then(crate::domain::property::timestamp_to_chrono),
        })
    }
}

/// Write-model for creating or updating a `Symbol`.
///
/// Every field defaults to [`FieldUpdate::Unchanged`] - only fields you
/// explicitly set with [`FieldUpdate::Set`] (or `.into()`) or clear with
/// [`FieldUpdate::Clear`] end up in the wire request. This is the
/// distinction the raw `.proto` docs describe as "only non-null fields are
/// updated": use `typed_builder`'s setters for the fields you care about and
/// leave the rest at their default.
///
/// # Example
/// ```ignore
/// use tacticalapi_rs::domain::symbol::{SymbolUpdate, MilSymbolCode};
/// use tacticalapi_rs::domain::location::{Location, GeoPoint};
/// use tacticalapi_rs::domain::property::FieldUpdate;
/// use tacticalapi_rs::identity::StaticReporter;
///
/// let update = SymbolUpdate::builder()
///     .name(FieldUpdate::set("Drone-07"))
///     .symbol_identifier(FieldUpdate::set(MilSymbolCode::mil2525c("SFGPEWTM--*****")))
///     .location(FieldUpdate::set(Location::Point {
///         name: None,
///         point: GeoPoint::new(53.0793, 8.8017),
///         course_deg: None,
///         speed_mps: None,
///     }))
///     .build();
///
/// let reporter = StaticReporter::fallback();
/// let wire = update.to_update(uuid::Uuid::new_v4(), &reporter);
/// ```
#[derive(Debug, Clone, TypedBuilder)]
#[builder(field_defaults(default))]
pub struct SymbolUpdate {
    pub name: FieldUpdate<String>,
    pub additional_information: FieldUpdate<String>,
    pub location: FieldUpdate<Location>,
    pub symbol_identifier: FieldUpdate<MilSymbolCode>,
    pub higher_formation: FieldUpdate<String>,
    pub reinforcement: FieldUpdate<pb::ReinforcementType>,
    pub start_time: FieldUpdate<DateTime<Utc>>,
    pub end_time: FieldUpdate<DateTime<Utc>>,
    pub equipment_type: FieldUpdate<String>,
    pub quantity: FieldUpdate<i32>,
    pub staff_comment: FieldUpdate<String>,
    pub expiry_time: FieldUpdate<DateTime<Utc>>,
}

impl SymbolUpdate {
    /// Assembles the full `UpdateSituationObject` wire message for this
    /// update, addressed to `identity` and attributed to `ctx`.
    pub fn to_update(
        self,
        identity: impl IntoIdentity,
        ctx: &dyn ReporterContext,
    ) -> pb::UpdateSituationObject {
        let env = UpdateEnvelope::new(identity, ctx);

        let update = pb::UpdateSymbol {
            identity: Some(env.identity),
            reporter: Some(env.reporter),
            reporting_time: Some(env.reporting_time),
            expiry_time: timestamp_property(self.expiry_time, |content| {
                pb::UpdatePropertyTimestamp { content }
            }),
            foreign_key: None,
            location: simple_property(self.location, |content| pb::UpdatePropertyLocation {
                content: content.map(Into::into),
            }),
            name: simple_property(self.name, |content| pb::UpdatePropertyString { content }),
            additional_information: simple_property(self.additional_information, |content| {
                pb::UpdatePropertyString { content }
            }),
            symbol_identifier: simple_property(self.symbol_identifier, |content| {
                pb::UpdatePropertySymbolIdentifier {
                    content: content.map(Into::into),
                }
            }),
            higher_formation: simple_property(self.higher_formation, |content| {
                pb::UpdatePropertyString { content }
            }),
            reinforcement: enum_property(self.reinforcement.map(|v| v as i32), |content| {
                pb::UpdatePropertyReinforcement { content }
            }),
            start_time: timestamp_property(self.start_time, |content| pb::UpdatePropertyTimestamp {
                content,
            }),
            end_time: timestamp_property(self.end_time, |content| pb::UpdatePropertyTimestamp {
                content,
            }),
            equipment_type: simple_property(self.equipment_type, |content| {
                pb::UpdatePropertyString { content }
            }),
            quantity: simple_property(self.quantity, |content| pb::UpdatePropertyInt { content }),
            staff_comment: simple_property(self.staff_comment, |content| {
                pb::UpdatePropertyString { content }
            }),
            dimension: None,
        };

        pb::UpdateSituationObject {
            r#type: Some(pb::update_situation_object::Type::Symbol(update)),
        }
    }
}
