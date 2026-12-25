// SPDX-License-Identifier: MIT

use netlink_packet_route::route::RouteMessage;

use crate::{
    flags::{append_flags, replacement_flags, DEFAULT_NEW_FLAGS},
    Error, Handle, RouteDelRequest, RouteDumpRequest, RouteLookupRequest,
    RouteNewRequest,
};

#[derive(Debug, Clone)]
pub struct RouteHandle(Handle);

impl RouteHandle {
    pub fn new(handle: Handle) -> Self {
        RouteHandle(handle)
    }

    /// Dump routing table entries (equivalent to `ip route show`).
    ///
    /// Use [`RouteDumpRequest::match_family`],
    /// [`RouteDumpRequest::match_table`], and the other match methods to
    /// restrict the dump. Only selectors supported by kernel route dumps are
    /// exposed by those methods. Scope can be filtered in userspace with
    /// [`RouteDumpRequest::filter_scope`]. Destination, source, and TOS must
    /// be filtered by the caller. The `match_*` selectors are enforced by the
    /// kernel when `NETLINK_GET_STRICT_CHK` is enabled and by `execute()` in
    /// userspace otherwise. Use `rtnetlink::new_connection_with_strict_check()`
    /// to enable kernel-side filtering and strict request validation.
    pub fn dump(&self) -> RouteDumpRequest {
        RouteDumpRequest::new(self.0.clone())
    }

    /// Look up one route (equivalent to `ip route get`).
    ///
    /// The [`RouteMessage`] is the full route lookup key. Use
    /// `RouteMessageBuilder::<IpAddr>::new()` rather than
    /// `RouteMessageBuilder::<IpAddr>::new_static()`: add-oriented fields
    /// such as a main table, static protocol, and unicast route type are
    /// invalid for a lookup request. Such messages are rejected with
    /// [`Error::InvalidRouteLookup`]. This method never sets `NLM_F_DUMP`.
    pub fn lookup(
        &self,
        route: RouteMessage,
    ) -> Result<RouteLookupRequest, Error> {
        RouteLookupRequest::new(self.0.clone(), route)
    }

    /// Add a routing table entry (equivalent to `ip route add`).
    ///
    /// The [`RouteMessage`] can be built by
    /// `RouteMessageBuilder::<IpAddr>::new()`. Use [`RouteHandle::add_static`]
    /// to fill the static route defaults for unspecified fields, or
    /// `RouteMessageBuilder::<IpAddr>::new_static()` to construct the message
    /// with those defaults. Use
    /// [`RouteHandle::replace`] for `ip route replace`, or
    /// [`RouteHandle::append`] for `ip route append`.
    pub fn add(&self, route: RouteMessage) -> RouteNewRequest {
        RouteNewRequest::new(self.0.clone(), route)
    }

    /// Replace a routing table entry (equivalent to `ip route replace`).
    ///
    /// The route replaces the existing matching entry or is created when none
    /// exists. Use `RouteMessageBuilder::<IpAddr>::new_static()` to construct
    /// a message with the static route defaults.
    pub fn replace(&self, route: RouteMessage) -> RouteNewRequest {
        RouteNewRequest::new(self.0.clone(), route)
            .set_flags(replacement_flags(DEFAULT_NEW_FLAGS))
    }

    /// Append a routing table entry (equivalent to `ip route append`).
    ///
    /// The route is appended after existing routes with the same prefix and
    /// priority. Use `RouteMessageBuilder::<IpAddr>::new_static()` to
    /// construct a message with the static route defaults.
    pub fn append(&self, route: RouteMessage) -> RouteNewRequest {
        RouteNewRequest::new(self.0.clone(), route)
            .set_flags(append_flags(DEFAULT_NEW_FLAGS))
    }

    /// Add a routing table entry using static route defaults.
    ///
    /// This is equivalent to [`RouteHandle::add`] after filling the main
    /// table, [crate::packet_route::route::RouteProtocol::Static],
    /// [crate::packet_route::route::RouteScope::Universe], and
    /// [crate::packet_route::route::RouteType::Unicast] into fields left
    /// unspecified. Explicit table, protocol, kind, or a table above 255 set
    /// through `RTA_TABLE` is preserved.
    pub fn add_static(&self, route: RouteMessage) -> RouteNewRequest {
        RouteNewRequest::new_static(self.0.clone(), route)
    }

    /// Delete the given routing table entry (equivalent to `ip route del`)
    /// The `RouteMessage` could be built by [crate::RouteMessageBuilder].
    pub fn del(&self, route: RouteMessage) -> RouteDelRequest {
        RouteDelRequest::new(self.0.clone(), route)
    }
}
