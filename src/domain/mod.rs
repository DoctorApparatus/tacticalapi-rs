//! Ergonomic, trait-driven wrappers around the raw [`crate::pb`] types.
//!
//! The wire format models three recurring shapes that are awkward to work
//! with directly:
//!
//! 1. Every property is `{ creation_meta_data, content }` on read and
//!    `{ content }` on write - see [`property`].
//! 2. Every write-side message repeats `{ identity, reporter,
//!    reporting_time }` - also [`property::UpdateEnvelope`].
//! 3. "Don't touch this field" and "clear this field" are both real,
//!    distinct states a naive `Option<T>` can't represent - see
//!    [`property::FieldUpdate`].
//!
//! [`symbol`] fully implements this pattern for the `Symbol` situation
//! object kind (points/lines/areas on the map - what a tracked drone shows
//! up as); it's the template to follow for the other ten kinds
//! (`ActionTask`, `ActionEvent`, `Route`, `OrganizationUnit`, the document
//! types, ...), which aren't implemented here to avoid a few thousand lines
//! of near-identical boilerplate for kinds this crate's first user doesn't
//! need yet. Everything is still reachable through [`crate::pb`] directly in
//! the meantime.

pub mod location;
pub mod property;
pub mod symbol;

pub use location::{GeoPoint, Location};
pub use property::{FieldUpdate, Provenance};
pub use symbol::{MilSymbolCode, Symbol, SymbolUpdate};
