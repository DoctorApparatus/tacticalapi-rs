//! [`GrpcSituationClient`]: the real-transport implementation of
//! [`SituationClient`].

use crate::client::{SituationClient, SituationObjectEventStream};
use crate::error::{Result, TacticalApiError};
use crate::pb::{self, situation_client};
use async_trait::async_trait;
use bytes::Bytes;
use http_body::Body;
use tonic::body::BoxBody;
use tonic::client::GrpcService;
use tonic::Request;

/// A [`SituationClient`] backed by a real `tonic` channel.
///
/// Generic over the underlying `tonic::client::GrpcService` so it composes
/// with any `tower` middleware stack you build yourself - TLS, auth headers,
/// retries, tracing spans, or grpc-web translation. Construct the inner
/// service however fits your deployment (see [`Self::connect`] and
/// [`Self::connect_grpc_web`] for the two common cases) and hand it to
/// [`Self::new`].
#[derive(Clone)]
pub struct GrpcSituationClient<T> {
    inner: situation_client::SituationClient<T>,
}

impl<T> GrpcSituationClient<T>
where
    T: GrpcService<BoxBody>,
    T::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
    T::ResponseBody: Body<Data = Bytes> + Send + 'static,
    <T::ResponseBody as Body>::Error: Into<Box<dyn std::error::Error + Send + Sync>> + Send,
{
    /// Wrap an already-configured tonic client service.
    pub fn new(service: T) -> Self {
        Self {
            inner: situation_client::SituationClient::new(service),
        }
    }

    fn check_header(header: Option<pb::ResponseHeader>) -> Result<()> {
        match header {
            Some(pb::ResponseHeader {
                success: true,
                ..
            }) => Ok(()),
            Some(pb::ResponseHeader {
                success: false,
                error_message,
            }) => Err(TacticalApiError::ServerError(
                error_message.unwrap_or_else(|| "unspecified server error".to_owned()),
            )),
            None => Err(TacticalApiError::ServerError(
                "response missing ResponseHeader".to_owned(),
            )),
        }
    }
}

#[async_trait]
impl<T> SituationClient for GrpcSituationClient<T>
where
    T: GrpcService<BoxBody> + Clone + Send + Sync + 'static,
    T::Future: Send,
    T::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
    T::ResponseBody: Body<Data = Bytes> + Send + 'static,
    <T::ResponseBody as Body>::Error: Into<Box<dyn std::error::Error + Send + Sync>> + Send,
{
    #[tracing::instrument(skip(self))]
    async fn get_situation_objects(&self) -> Result<Vec<pb::SituationObject>> {
        let mut client = self.inner.clone();
        let response = client
            .get_situation_objects(Request::new(pb::GetSituationObjectsRequest {}))
            .await?
            .into_inner();
        Self::check_header(response.header)?;
        Ok(response.situation_objects)
    }

    #[tracing::instrument(skip(self, objects), fields(count = objects.len()))]
    async fn add_or_update_situation_objects(
        &self,
        objects: Vec<pb::UpdateSituationObject>,
    ) -> Result<()> {
        let mut client = self.inner.clone();
        let response = client
            .add_or_update_situation_objects(Request::new(
                pb::AddOrUpdateSituationObjectsRequest {
                    situation_objects: objects,
                },
            ))
            .await?
            .into_inner();
        Self::check_header(response.header)
    }

    #[tracing::instrument(skip(self, objects), fields(count = objects.len()))]
    async fn delete_situation_objects(
        &self,
        objects: Vec<pb::DeleteSituationObject>,
    ) -> Result<()> {
        let mut client = self.inner.clone();
        let response = client
            .delete_situation_objects(Request::new(pb::DeleteSituationObjectsRequest {
                situation_objects: objects,
            }))
            .await?
            .into_inner();
        Self::check_header(response.header)
    }

    #[tracing::instrument(skip(self))]
    async fn subscribe_situation_object_events(&self) -> Result<SituationObjectEventStream> {
        use tokio_stream::StreamExt;

        let mut client = self.inner.clone();
        let stream = client
            .subscribe_situation_object_events(Request::new(
                pb::SubscribeSituationObjectEventsRequest {},
            ))
            .await?
            .into_inner();

        let mapped = stream.map(|item| {
            let response = item?;
            Self::check_header(response.header)?;
            Ok(response.situation_objects)
        });

        Ok(Box::pin(mapped))
    }
}

/// Native HTTP/2 gRPC transport, the default and preferred choice on an
/// internal/air-gapped network segment.
#[cfg(feature = "grpc")]
mod native {
    use super::*;
    use tonic::transport::{Channel, Endpoint};

    impl GrpcSituationClient<Channel> {
        /// Connects immediately, returning once the TCP/TLS handshake has
        /// completed.
        ///
        /// `endpoint` accepts anything `tonic::transport::Endpoint` can be
        /// built from - a `&'static str`, a `String`, or an `Endpoint`/`Uri`
        /// you configured yourself (TLS, timeouts, ...). Parsing the URI can
        /// fail, so this returns `Result` rather than taking `impl
        /// Into<Endpoint>`.
        pub async fn connect<D>(endpoint: D) -> Result<Self>
        where
            D: TryInto<Endpoint>,
            D::Error: Into<tonic::transport::Error>,
        {
            let endpoint = endpoint.try_into().map_err(Into::into)?;
            let channel = endpoint.connect().await?;
            Ok(Self::new(channel))
        }

        /// Builds a client without connecting yet; the connection is
        /// established lazily on first RPC. Useful when the TacticalAPI
        /// endpoint may not be reachable yet at startup (e.g. waiting on a
        /// sidecar or VPN tunnel to come up).
        pub fn connect_lazy<D>(endpoint: D) -> Result<Self>
        where
            D: TryInto<Endpoint>,
            D::Error: Into<tonic::transport::Error>,
        {
            let endpoint = endpoint.try_into().map_err(Into::into)?;
            let channel = endpoint.connect_lazy();
            Ok(Self::new(channel))
        }
    }
}

/// grpc-web transport, matching the protocol spoken by the reference C#
/// test client (`Grpc.Net.Client.Web`). Needed when TacticalAPI sits behind
/// a gateway/proxy that only terminates grpc-web (typically anything meant
/// to also be reachable from a browser-based C4I frontend).
#[cfg(feature = "grpc-web")]
mod web {
    use super::*;
    use http::Uri;
    use hyper_util::client::legacy::connect::HttpConnector;
    use hyper_util::client::legacy::Client as HyperClient;
    use hyper_util::rt::TokioExecutor;
    use tonic_web::{GrpcWebClientLayer, GrpcWebClientService};

    /// The concrete grpc-web transport type, exposed so it can be named in
    /// application code (e.g. to store a `GrpcSituationClient<GrpcWebChannel>`
    /// in a struct field).
    pub type GrpcWebChannel = GrpcWebClientService<HyperClient<HttpConnector, BoxBody>>;

    impl GrpcSituationClient<GrpcWebChannel> {
        /// Connects to a TacticalAPI gateway that speaks grpc-web (plain
        /// HTTP/1.1, no TLS ALPN negotiation required).
        ///
        /// `origin` is the base URL of the gateway, e.g.
        /// `http://localhost:4268` to match the reference C# test client.
        pub fn connect_grpc_web(origin: Uri) -> Result<Self> {
            let http_client = HyperClient::builder(TokioExecutor::new()).build_http();
            let service = tower::ServiceBuilder::new()
                .layer(GrpcWebClientLayer::new())
                .service(http_client);
            let inner = situation_client::SituationClient::with_origin(service, origin);
            Ok(GrpcSituationClient { inner })
        }
    }
}

#[cfg(feature = "grpc-web")]
pub use web::GrpcWebChannel;
