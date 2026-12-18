// SPDX-License-Identifier: MIT

use std::{future::Future, sync::Arc};

use futures_util::stream::{Stream, StreamExt};
use netlink_packet_core::NetlinkMessage;
use netlink_packet_route::RouteNetlinkMessage;
use netlink_proto::{sys::SocketAddr, ConnectionHandle, NetlinkProtoError};

#[cfg(not(target_os = "freebsd"))]
use crate::NetnsHandle;
use crate::{
    AddrLabelHandle, AddressHandle, Error, LinkHandle, NeighbourHandle,
    RouteHandle, RuleHandle,
};
#[cfg(not(target_os = "freebsd"))]
use crate::{
    QDiscHandle, TrafficChainHandle, TrafficClassHandle, TrafficFilterHandle,
};

#[derive(Clone, Debug)]
pub struct Handle {
    connection: ConnectionHandle<RouteNetlinkMessage>,
    has_kernel_dump_filter: bool,
}

impl Handle {
    pub(crate) fn new(conn: ConnectionHandle<RouteNetlinkMessage>) -> Self {
        Handle {
            connection: conn,
            has_kernel_dump_filter: false,
        }
    }

    /// Mark this handle as using a socket with `NETLINK_GET_STRICT_CHK`
    /// enabled.
    ///
    /// For route and address dump requests, this makes `execute()` rely on
    /// the kernel to apply their `match_*` filters instead of filtering results
    /// in userspace. With this mark, `execute()` performs no userspace
    /// post-filtering for strict route dumps and the kernel result is
    /// authoritative. Route criteria that cannot be kernel dump filters, such
    /// as scope, destination, source, and TOS, remain the caller's
    /// responsibility. Link name and interface-index selectors use exact
    /// lookups, link dump master and kind filters are applied by the kernel,
    /// and neighbour and rule dumps have no userspace fallback. These link,
    /// neighbour, and rule cases are unaffected by this mark. Call it after
    /// enabling
    /// `NETLINK_GET_STRICT_CHK` on the underlying socket (accessible through
    /// `connection.socket_ref().socket_ref()`) with
    /// `set_netlink_strict_chk(true)`.
    ///
    /// `new_connection_with_strict_check()` and
    /// `from_socket_with_strict_check()` call this automatically. Callers that
    /// create a connection with `new_connection_with_socket()` or
    /// `from_socket()` must call it manually; otherwise route and address dump
    /// requests keep filtering in userspace even when strict checking is
    /// enabled.
    pub fn mark_has_kernel_dump_filter(&mut self) {
        self.has_kernel_dump_filter = true;
    }

    pub(crate) fn has_kernel_dump_filter(&self) -> bool {
        self.has_kernel_dump_filter
    }

    pub fn request(
        &mut self,
        message: NetlinkMessage<RouteNetlinkMessage>,
    ) -> Result<
        impl Stream<Item = Result<NetlinkMessage<RouteNetlinkMessage>, Error>>
            + Send
            // `use<>` captures no generic parameters or lifetimes, so the
            // returned stream does not borrow `self`.
            + use<>,
        Error,
    > {
        let response = self
            .connection
            .request(message, SocketAddr::new(0, 0))
            .map_err(Error::NetlinkProtoError)?;
        Ok(response.map(|item| item.map_err(Error::NetlinkProtoError)))
    }

    /// Resolves once the underlying connection has terminated.
    ///
    /// Yields `Ok(())` after a clean shutdown, or the terminal error that
    /// stopped the connection. The unsolicited message stream returned by
    /// `rtnetlink::new_multicast_connection()` also yields that error as its
    /// final item; this future additionally lets callers observe termination
    /// without polling the message stream.
    pub fn closed(
        &self,
    ) -> impl Future<Output = Result<(), Arc<NetlinkProtoError>>>
           + Send
           // `use<>` captures no generic parameters or lifetimes, so the
           // returned future does not borrow `self`.
           + use<> {
        self.connection.closed()
    }

    pub fn notify(
        &mut self,
        msg: NetlinkMessage<RouteNetlinkMessage>,
    ) -> Result<(), Error> {
        self.connection
            .notify(msg, SocketAddr::new(0, 0))
            .map_err(Error::NetlinkProtoError)?;
        Ok(())
    }

    /// Create a new handle, specifically for link requests (equivalent to `ip
    /// link` commands)
    pub fn link(&self) -> LinkHandle {
        LinkHandle::new(self.clone())
    }

    /// Create a new handle for network namespace requests.
    #[cfg(not(target_os = "freebsd"))]
    pub fn netns(&self) -> NetnsHandle {
        NetnsHandle::new(self.clone())
    }

    /// Create a new handle, specifically for address requests (equivalent to
    /// `ip addr` commands)
    pub fn address(&self) -> AddressHandle {
        AddressHandle::new(self.clone())
    }

    /// Create a new handle, specifically for address label requests
    /// (equivalent to `ip addrlabel` commands)
    pub fn addrlabel(&self) -> AddrLabelHandle {
        AddrLabelHandle::new(self.clone())
    }

    /// Create a new handle, specifically for routing table requests (equivalent
    /// to `ip route` commands)
    pub fn route(&self) -> RouteHandle {
        RouteHandle::new(self.clone())
    }

    /// Create a new handle, specifically for routing rule requests (equivalent
    /// to `ip rule` commands)
    pub fn rule(&self) -> RuleHandle {
        RuleHandle::new(self.clone())
    }

    /// Create a new handle for neighbour requests (equivalent to
    /// `ip neighbour` commands)
    pub fn neighbour(&self) -> NeighbourHandle {
        NeighbourHandle::new(self.clone())
    }

    /// Create a new handle, specifically for traffic control qdisc requests
    /// (equivalent to `tc qdisc show` commands)
    #[cfg(not(target_os = "freebsd"))]
    pub fn qdisc(&self) -> QDiscHandle {
        QDiscHandle::new(self.clone())
    }

    /// Create a new handle for traffic control class requests
    /// (equivalent to `tc class` commands).
    ///
    /// Set the target on the request, for example
    /// `handle.traffic_class().dump().dev(ifindex)`.
    #[cfg(not(target_os = "freebsd"))]
    pub fn traffic_class(&self) -> TrafficClassHandle {
        TrafficClassHandle::new(self.clone())
    }

    /// Create a new handle for traffic control filter requests
    /// (equivalent to `tc filter` commands).
    ///
    /// Set the target on the request, for example
    /// `handle.traffic_filter().dump().dev(ifindex)` or
    /// `handle.traffic_filter().dump().block(block_index)`.
    #[cfg(not(target_os = "freebsd"))]
    pub fn traffic_filter(&self) -> TrafficFilterHandle {
        TrafficFilterHandle::new(self.clone())
    }

    /// Create a new handle for traffic control chain requests
    /// (equivalent to `tc chain` commands).
    ///
    /// Set the target on the request, for example
    /// `handle.traffic_chain().dump().dev(ifindex)`.
    #[cfg(not(target_os = "freebsd"))]
    pub fn traffic_chain(&self) -> TrafficChainHandle {
        TrafficChainHandle::new(self.clone())
    }
}
