//! A trait-based Rust client for Rheinmetall's [TacticalAPI][repo], the gRPC
//! interface to a situational-awareness system's "Situation" service
//! (symbols, tasks, events, routes, and documents plotted on a tactical
//! map).
//!
//! [repo]: https://github.com/Rheinmetall/tacticalapi
//!
//! # Layout
//!
//! - [`pb`] - generated protobuf/gRPC bindings, vendored from the upstream
//!   `.proto` files under `proto/`. The ground truth; everything else is a
//!   convenience layer on top.
//! - [`client`] - the [`client::SituationClient`] trait plus a real
//!   transport implementation ([`client::grpc::GrpcSituationClient`]) that's
//!   generic over any `tower`/`tonic` service, so native gRPC, grpc-web, and
//!   mocked-for-tests all implement the same trait.
//! - [`identity`] - `Identity` construction and the [`identity::ReporterContext`]
//!   trait every write attributes itself to.
//! - [`error`] - [`error::TacticalApiError`] and [`error::ConversionError`].
//! - [`domain`] - ergonomic read/write wrappers around the `pb` oneofs and
//!   property boilerplate, fully implemented for `Symbol` as the reference
//!   pattern for the other situation object kinds.
//!
//! # Minimal example
//!
//! ```ignore
//! use tacticalapi_rs::client::grpc::GrpcSituationClient;
//! use tacticalapi_rs::client::SituationClient;
//! use tacticalapi_rs::domain::{SymbolUpdate, MilSymbolCode};
//! use tacticalapi_rs::domain::property::FieldUpdate;
//! use tacticalapi_rs::identity::StaticReporter;
//!
//! #[tokio::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let client = GrpcSituationClient::connect("http://localhost:4268").await?;
//!     let reporter = StaticReporter::fallback();
//!
//!     let update = SymbolUpdate::builder()
//!         .name(FieldUpdate::set("Drone-07"))
//!         .symbol_identifier(FieldUpdate::set(MilSymbolCode::mil2525c("SFGPEWTM--*****")))
//!         .build()
//!         .to_update(uuid::Uuid::new_v4(), &reporter);
//!
//!     client.add_or_update_situation_objects(vec![update]).await?;
//!
//!     for object in client.get_situation_objects().await? {
//!         println!("{object:?}");
//!     }
//!
//!     Ok(())
//! }
//! ```

pub mod client;
pub mod domain;
pub mod error;
pub mod identity;

#[allow(clippy::all)]
pub mod pb;

pub use error::{ConversionError, Result, TacticalApiError};
