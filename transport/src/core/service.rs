//! Tower service helpers for Milon invoke transports.

use crate::{RequestPacket, ResponsePacket, TransportError};
use tower::{Service, util::BoxCloneService};

pub trait Transport:
    Service<RequestPacket, Response = ResponsePacket, Error = TransportError>
    + Clone
    + Send
    + Sync
    + 'static
where
    Self::Future: Send + 'static,
{
}

impl<T> Transport for T
where
    T: Service<RequestPacket, Response = ResponsePacket, Error = TransportError>
        + Clone
        + Send
        + Sync
        + 'static,
    T::Future: Send + 'static,
{
}

pub type BoxTransport = BoxCloneService<RequestPacket, ResponsePacket, TransportError>;
pub type BoxTransportFuture = <BoxTransport as Service<RequestPacket>>::Future;

pub trait IntoBoxTransport {
    /// Erases the concrete transport type while retaining cloneability.
    fn into_box_transport(self) -> BoxTransport;
}

impl<T> IntoBoxTransport for T
where
    T: Service<RequestPacket, Response = ResponsePacket, Error = TransportError>
        + Clone
        + Send
        + Sync
        + 'static,
    T::Future: Send + 'static,
{
    fn into_box_transport(self) -> BoxTransport {
        BoxCloneService::new(self)
    }
}
