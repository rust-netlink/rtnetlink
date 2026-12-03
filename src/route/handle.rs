// SPDX-License-Identifier: MIT

use netlink_packet_route::route::RouteMessage;

use crate::{
    Handle, RouteDelRequest, RouteDumpRequest, RouteGetRequest,
    RouteLookupRequest, RouteNewRequest,
};

#[derive(Debug, Clone)]
pub struct RouteHandle(Handle);

impl RouteHandle {
    pub fn new(handle: Handle) -> Self {
        RouteHandle(handle)
    }

    /// Perform a general `RTM_GETROUTE` request.
    ///
    /// This preserves the historical behavior: the request is a dump unless
    /// the message contains a `Destination` attribute, in which case it is an
    /// exact route lookup. New code should prefer [`RouteHandle::dump`] or
    /// [`RouteHandle::lookup`].
    pub fn get(&self, route: RouteMessage) -> RouteGetRequest {
        RouteGetRequest::new(self.0.clone(), route)
    }

    /// Dump routing table entries (equivalent to `ip route show`).
    ///
    /// Use [`RouteDumpRequest::match_family`],
    /// [`RouteDumpRequest::match_table`], and the other kernel-side filters to
    /// restrict the dump. In order to perform kernel-side dump filtering,
    /// enable `NETLINK_GET_STRICT_CHK` via
    /// `rtnetlink::sys::Socket::set_netlink_get_strict_chk(true)` or use
    /// `rtnetlink::new_connection_with_strict_check()`.
    pub fn dump(&self) -> RouteDumpRequest {
        RouteDumpRequest::new(self.0.clone())
    }

    /// Look up one route (equivalent to `ip route get`).
    ///
    /// The [`RouteMessage`] is the full route lookup key and can be built with
    /// [`crate::RouteMessageBuilder`]. This method never sets `NLM_F_DUMP`.
    pub fn lookup(&self, route: RouteMessage) -> RouteLookupRequest {
        RouteLookupRequest::new(self.0.clone(), route)
    }

    /// Add a routing table entry (equivalent to `ip route add`).
    ///
    /// The `RouteMessage` could be built by [crate::RouteMessageBuilder].
    /// Use [`RouteNewRequest::replace`] for `ip route replace`, or
    /// [`RouteNewRequest::append`] for `ip route append`.
    pub fn add(&self, route: RouteMessage) -> RouteNewRequest {
        RouteNewRequest::new(self.0.clone(), route)
    }

    /// Delete the given routing table entry (equivalent to `ip route del`)
    /// The `RouteMessage` could be built by [crate::RouteMessageBuilder].
    pub fn del(&self, route: RouteMessage) -> RouteDelRequest {
        RouteDelRequest::new(self.0.clone(), route)
    }
}
