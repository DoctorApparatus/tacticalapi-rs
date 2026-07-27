//! Trait-based abstraction over the `Situation` gRPC service.
//!
//! [`SituationClient`] is the seam between this crate and any particular
//! transport. Depend on `dyn SituationClient` (or a generic `C:
//! SituationClient`) in your own code and you get, for free:
//!
//! - swappable transport (native gRPC vs. grpc-web, see [`grpc`]),
//! - a mock implementation for unit tests without spinning up a server,
//! - the ability to decorate calls (retry, circuit-breaking, metrics) by
//!   wrapping one `SituationClient` in another.

#[cfg(feature = "grpc")]
pub mod grpc;

use crate::error::Result;
use crate::pb;
use async_trait::async_trait;
use futures_core::Stream;
use std::pin::Pin;

/// A stream of situation-object batches, as produced by
/// `SubscribeSituationObjectEvents`.
pub type SituationObjectEventStream =
    Pin<Box<dyn Stream<Item = Result<Vec<pb::SituationObject>>> + Send>>;

/// The four operations exposed by the TacticalAPI `Situation` service.
///
/// Implementations should treat `ResponseHeader.success == false` as an
/// error (`TacticalApiError::ServerError`) rather than surfacing it to
/// callers as an `Ok` value - see [`grpc::GrpcSituationClient`] for the
/// reference behavior.
#[async_trait]
pub trait SituationClient: Send + Sync {
    /// Returns all non-deleted situation objects currently visible.
    async fn get_situation_objects(&self) -> Result<Vec<pb::SituationObject>>;

    /// Creates or updates situation objects. Only non-null fields on each
    /// `UpdateSituationObject` are applied.
    async fn add_or_update_situation_objects(
        &self,
        objects: Vec<pb::UpdateSituationObject>,
    ) -> Result<()>;

    /// Marks situation objects as deleted.
    async fn delete_situation_objects(&self, objects: Vec<pb::DeleteSituationObject>)
        -> Result<()>;

    /// Subscribes to the live situation object stream. The first batch
    /// contains all currently non-deleted objects; subsequent batches are
    /// incremental events.
    async fn subscribe_situation_object_events(&self) -> Result<SituationObjectEventStream>;
}

// Blanket impl so `Arc<dyn SituationClient>` / `Box<dyn SituationClient>`
// compose transparently with generic code written against `C: SituationClient`.
#[async_trait]
impl<C: SituationClient + ?Sized> SituationClient for std::sync::Arc<C> {
    async fn get_situation_objects(&self) -> Result<Vec<pb::SituationObject>> {
        (**self).get_situation_objects().await
    }

    async fn add_or_update_situation_objects(
        &self,
        objects: Vec<pb::UpdateSituationObject>,
    ) -> Result<()> {
        (**self).add_or_update_situation_objects(objects).await
    }

    async fn delete_situation_objects(
        &self,
        objects: Vec<pb::DeleteSituationObject>,
    ) -> Result<()> {
        (**self).delete_situation_objects(objects).await
    }

    async fn subscribe_situation_object_events(&self) -> Result<SituationObjectEventStream> {
        (**self).subscribe_situation_object_events().await
    }
}
