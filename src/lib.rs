// SPDX-License-Identifier: MIT

//! This crate provides methods to manipulate networking resources (links,
//! addresses, arp tables, route tables) via the netlink protocol.
//!
//! # Upstream crate re-exports
//!
//! The [`packet_core`], [`packet_route`] and [`proto`] modules re-export the
//! upstream crates whose types are part of this crate's public API. `rtnetlink
//! 1.x` relies on the `1.x` semver releases of those crates; an upstream major
//! release requires a matching `rtnetlink` major release.
//!
//! # IPv6 statistics wire layout
//!
//! Linux 6.15 reordered the `IPSTATS_MIB_*` entries used by
//! `IFLA_INET6_STATS`. The payload size and leading `IPSTATS_MIB_MAX` count did
//! not change, so received netlink packets cannot identify the layout.
//!
//! Enable the opt-in `pre-6.15` feature of this crate to forward
//! `netlink-packet-route/pre-6.15` and use the pre-6.15 layout when parsing or
//! emitting IPv6 interface statistics through [`packet_route`]. Leave the
//! feature disabled for Linux 6.15 and newer kernels. Vendor kernels that
//! backport or revert the UAPI change must follow the kernel's actual wire
//! layout. The feature is not part of the default features.
//!
//! Cargo unifies features across a dependency graph, while this feature
//! changes wire semantics. Enable it in the final application, not in a
//! library that must support both layouts. For mixed-version or
//! captured-packet processing, use separate builds with the appropriate
//! feature setting.
//!
//! # Query requests
//!
//! Route queries use the explicit `dump()` and `lookup()` methods. Link
//! queries use [`LinkGetRequest`] for both dumps and exact lookups. Address,
//! neighbour, and rule queries use explicit `dump()` methods; address and
//! neighbour queries also provide `lookup()`.
//!
//! # Dump filtering
//!
//! Route and address dump requests expose only selectors that the kernel can
//! apply to dump requests. When `NETLINK_GET_STRICT_CHK` is enabled, the
//! kernel applies these selectors and `execute()` performs no userspace
//! post-filtering: every yielded message already matched the requested
//! filters. Otherwise, the request emulates these selectors in userspace
//! before yielding messages.
//!
//! With strict checking, the kernel supports route dump filtering only by
//! address family, protocol, route type, routing table, and output interface.
//! Scope, destination, source, and TOS are not supported as strict route dump
//! filters and are therefore not exposed as `match_*()` methods on
//! [`RouteDumpRequest`]. Scope filtering is available as a userspace-only
//! helper, [`RouteDumpRequest::filter_scope()`], which is separate from the
//! kernel/userspace `match_*()` design and always filters in `execute()`.
//! Callers that need destination, source, or TOS filtering must filter the
//! returned route messages themselves, preferably before converting them into
//! another type. Callers using strict checking should not reapply
//! kernel-supported `match_*()` filters to the results.
//!
//! Link name and interface-index selectors turn a request into an exact
//! `RTM_GETLINK` lookup. Master and kind filters are sent to the kernel for
//! link dumps and checked in userspace when combined with an exact lookup.
//! Neighbour and rule dump requests have no userspace fallback; their
//! `match_*` criteria are sent to the kernel, which applies them even when
//! strict checking is disabled. Use
//! `rtnetlink::new_connection_with_strict_check()` to enable kernel-side route
//! and address filtering as well as strict request validation. Callers that
//! already have a socket can use `rtnetlink::from_socket_with_strict_check()`
//! instead.
//!
//! # Dump consistency
//!
//! Dump request streams check every reply header for `NLM_F_DUMP_INTR` and
//! report `NLMSG_OVERRUN` replies as [`Error::IncompleteDump`]. Because the
//! kernel may set `NLM_F_DUMP_INTR` only on the final `NLMSG_DONE` message,
//! entries can be yielded before the error. Discard entries from a stream
//! that yields [`Error::IncompleteDump`] and retry the dump.

#![allow(clippy::module_inception)]

pub use netlink_packet_core as packet_core;
pub use netlink_packet_route as packet_route;
pub use netlink_proto as proto;
pub use netlink_proto::sys;

mod addr;
mod addrlabel;
mod connection;
mod dump_filter;
mod dump_stream;
mod errors;
mod flags;
mod handle;
mod link;
mod macros;
mod multicast;
mod neighbour;
#[cfg(not(target_os = "freebsd"))]
mod netns;
mod route;
mod rule;
#[cfg(not(target_os = "freebsd"))]
mod traffic_control;

#[cfg(any(feature = "tokio_socket", feature = "async_io_socket"))]
pub use crate::connection::{
    new_connection, new_connection_with_strict_check, new_multicast_connection,
};
#[cfg(any(
    target_os = "linux",
    target_os = "fuchsia",
    target_os = "android"
))]
pub use crate::link::LinkBridgeVlan;
#[cfg(not(target_os = "freebsd"))]
pub use crate::netns::{
    NetnsAssignNsidRequest, NetnsGetNsidRequest, NetnsHandle, NetworkNamespace,
    NsidAssignment,
};
#[cfg(not(target_os = "freebsd"))]
pub use crate::traffic_control::{
    QDiscDelRequest, QDiscDumpRequest, QDiscHandle, QDiscNewRequest,
    TcMessageBuilder, TcTarget, TrafficChainDumpRequest, TrafficChainHandle,
    TrafficClassDumpRequest, TrafficClassHandle, TrafficFilterDelRequest,
    TrafficFilterDumpRequest, TrafficFilterHandle, TrafficFilterNewRequest,
};
pub use crate::{
    addr::{
        AddressDelRequest, AddressDumpRequest, AddressHandle,
        AddressLookupRequest, AddressMessageBuilder, AddressNewRequest,
    },
    addrlabel::{
        AddrLabelDelRequest, AddrLabelDumpRequest, AddrLabelHandle,
        AddrLabelMessageBuilder, AddrLabelNewRequest,
    },
    connection::{
        from_socket, from_socket_with_strict_check, new_connection_with_socket,
        new_multicast_connection_with_socket,
    },
    errors::Error,
    handle::Handle,
    link::{
        AfstatsRequest, LinkAmt, LinkBareudp, LinkBatAdv, LinkBond,
        LinkBondPort, LinkBridge, LinkBridgePort, LinkCan, LinkDelPropRequest,
        LinkDelRequest, LinkDsa, LinkDummy, LinkGeneve, LinkGetRequest,
        LinkGre, LinkGre6, LinkGtp, LinkHandle, LinkHsr, LinkIfb, LinkIp6Tnl,
        LinkIpIp, LinkIpVlan, LinkIpVtap, LinkIpoib, LinkMacSec, LinkMacVlan,
        LinkMacVtap, LinkMessageBuilder, LinkNetdevsim, LinkNetkit,
        LinkNewPropRequest, LinkNewRequest, LinkNlmon, LinkPfcp, LinkRmNet,
        LinkSetRequest, LinkSit, LinkTeam, LinkTun, LinkUnspec, LinkVcan,
        LinkVeth, LinkVirtWifi, LinkVlan, LinkVrf, LinkVti, LinkVti6,
        LinkVxcan, LinkVxlan, LinkWireguard, LinkWwan, LinkXfrm, QosMapping,
    },
    multicast::MulticastGroup,
    neighbour::{
        NeighbourDelRequest, NeighbourDumpRequest, NeighbourHandle,
        NeighbourLookupRequest, NeighbourMessageBuilder, NeighbourNewRequest,
    },
    route::{
        RouteDelRequest, RouteDumpRequest, RouteHandle, RouteLookupRequest,
        RouteMessageBuilder, RouteNewRequest, RouteNextHopBuilder,
    },
    rule::{
        RuleDelRequest, RuleDumpRequest, RuleHandle, RuleMessageBuilder,
        RuleNewRequest,
    },
};
