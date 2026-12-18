// SPDX-License-Identifier: MIT

use std::{
    marker::PhantomData,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
};

#[cfg(all(not(target_os = "android"), not(target_os = "freebsd")))]
use netlink_packet_route::route::{MplsLabel, RouteMplsIpTunnel};
#[cfg(not(target_os = "android"))]
use netlink_packet_route::route::{
    RouteIoam6Tunnel, RouteIp6Tunnel, RouteIpTunnel, RouteLwEncapType,
    RouteLwTunnelEncap, RouteRplIpTunnel, RouteSeg6IpTunnel,
    RouteSeg6LocalTunnel, RouteXfrmTunnel, Seg6Header, Seg6Mode,
};
use netlink_packet_route::{
    route::{
        RouteAddress, RouteAttribute, RouteFlags, RouteHeader, RouteMessage,
        RouteMplsTtlPropagation, RouteNextHop, RouteNextHopAttribute,
        RouteNextHopFlags, RouteProtocol, RouteRealm, RouteScope, RouteType,
        RouteVia,
    },
    AddressFamily, IpProtocol,
};

#[derive(Debug, Clone)]
#[must_use]
pub struct RouteMessageBuilder<T = IpAddr> {
    message: RouteMessage,
    _phantom: PhantomData<T>,
}

#[derive(Debug, Clone)]
#[must_use]
pub struct RouteNextHopBuilder {
    address_family: AddressFamily,
    nexthop: RouteNextHop,
}

impl<T> RouteMessageBuilder<T> {
    /// Create a builder whose message contains only the default
    /// [`RouteMessage`] values.
    ///
    /// In particular, the table, protocol, scope, and kind remain at their
    /// defaults. This makes the built message suitable for route dumps and
    /// lookups as well as operations which rely on kernel defaults. Use
    /// `new_static()` for static route addition defaults.
    fn new_no_address_family() -> Self {
        Self {
            message: RouteMessage::default(),
            _phantom: Default::default(),
        }
    }

    fn with_static_defaults(mut self) -> Self {
        apply_static_defaults(&mut self.message);
        self
    }

    /// Sets the input interface index.
    pub fn input_interface(mut self, ifindex: u32) -> Self {
        self.message.attributes.push(RouteAttribute::Iif(ifindex));
        self
    }

    /// Sets the output interface index.
    pub fn output_interface(mut self, ifindex: u32) -> Self {
        self.message.attributes.push(RouteAttribute::Oif(ifindex));
        self
    }

    /// Sets the IP protocol (`RTA_IP_PROTO`) of the packet to match when
    /// looking up a route.
    pub fn ip_protocol(mut self, protocol: IpProtocol) -> Self {
        self.message
            .attributes
            .push(RouteAttribute::IpProtocol(protocol));
        self
    }

    /// Sets the source port (`RTA_SPORT`) of the packet to match when
    /// looking up a route.
    pub fn sport(mut self, sport: u16) -> Self {
        self.message.attributes.push(RouteAttribute::Sport(sport));
        self
    }

    /// Sets the destination port (`RTA_DPORT`) of the packet to match when
    /// looking up a route.
    pub fn dport(mut self, dport: u16) -> Self {
        self.message.attributes.push(RouteAttribute::Dport(dport));
        self
    }

    /// Sets the IPv6 flow label (`RTA_FLOWLABEL`) of the packet to match
    /// when looking up a route.
    pub fn flowlabel(mut self, flowlabel: u32) -> Self {
        self.message
            .attributes
            .push(RouteAttribute::FlowLabel(flowlabel));
        self
    }

    /// Sets the output MPLS encapsulation labels.
    #[cfg(all(not(target_os = "android"), not(target_os = "freebsd")))]
    pub fn output_mpls(mut self, labels: Vec<MplsLabel>) -> Self {
        if labels.is_empty() {
            return self;
        }
        if self.message.header.address_family == AddressFamily::Mpls {
            self.message
                .attributes
                .push(RouteAttribute::NewDestinationLabels(labels));
        } else {
            self.message
                .attributes
                .push(RouteAttribute::EncapType(RouteLwEncapType::Mpls));
            let encap = RouteLwTunnelEncap::Mpls(
                RouteMplsIpTunnel::Destination(labels),
            );
            self.message
                .attributes
                .push(RouteAttribute::Encap(vec![encap]));
        }
        self
    }

    /// Sets the output SRv6 encapsulation segments.
    #[cfg(not(target_os = "android"))]
    pub fn output_seg6(
        mut self,
        mode: Seg6Mode,
        segments: Vec<Ipv6Addr>,
    ) -> Self {
        if segments.is_empty() {
            return self;
        }
        self.message
            .attributes
            .push(RouteAttribute::EncapType(RouteLwEncapType::Seg6));

        let mut header = Seg6Header::default();
        header.mode = mode;
        header.segments_left =
            u8::try_from(segments.len() - 1).unwrap_or(u8::MAX);
        header.segments = segments;

        let encap = RouteLwTunnelEncap::Seg6(RouteSeg6IpTunnel::Seg6(header));

        self.message
            .attributes
            .push(RouteAttribute::Encap(vec![encap]));

        self
    }

    /// Sets the SRv6 encapsulation (`encap seg6`) with the
    /// `SEG6_IPTUNNEL_*` attributes of the tunnel, e.g. the `tunsrc`,
    /// `hmac` and `lookup` arguments of `iproute2`.
    #[cfg(not(target_os = "android"))]
    pub fn encap_seg6(mut self, tunnel: Vec<RouteSeg6IpTunnel>) -> Self {
        if tunnel.is_empty() {
            return self;
        }
        self.message
            .attributes
            .push(RouteAttribute::EncapType(RouteLwEncapType::Seg6));
        let encap: Vec<RouteLwTunnelEncap> =
            tunnel.into_iter().map(RouteLwTunnelEncap::Seg6).collect();
        self.message.attributes.push(RouteAttribute::Encap(encap));
        self
    }

    /// Sets the IPv4 lightweight tunnel encapsulation (`encap ip`).
    #[cfg(not(target_os = "android"))]
    pub fn encap_ip(mut self, tunnel: Vec<RouteIpTunnel>) -> Self {
        if tunnel.is_empty() {
            return self;
        }
        self.message
            .attributes
            .push(RouteAttribute::EncapType(RouteLwEncapType::Ip));
        let encap: Vec<RouteLwTunnelEncap> =
            tunnel.into_iter().map(RouteLwTunnelEncap::Ip).collect();
        self.message.attributes.push(RouteAttribute::Encap(encap));
        self
    }

    /// Sets the IPv6 lightweight tunnel encapsulation (`encap ip6`).
    #[cfg(not(target_os = "android"))]
    pub fn encap_ip6(mut self, tunnel: Vec<RouteIp6Tunnel>) -> Self {
        if tunnel.is_empty() {
            return self;
        }
        self.message
            .attributes
            .push(RouteAttribute::EncapType(RouteLwEncapType::Ip6));
        let encap: Vec<RouteLwTunnelEncap> =
            tunnel.into_iter().map(RouteLwTunnelEncap::Ip6).collect();
        self.message.attributes.push(RouteAttribute::Encap(encap));
        self
    }

    /// Sets the XFRM lightweight tunnel encapsulation (`encap xfrm`).
    #[cfg(not(target_os = "android"))]
    pub fn encap_xfrm(mut self, tunnel: Vec<RouteXfrmTunnel>) -> Self {
        if tunnel.is_empty() {
            return self;
        }
        self.message
            .attributes
            .push(RouteAttribute::EncapType(RouteLwEncapType::Xfrm));
        let encap: Vec<RouteLwTunnelEncap> =
            tunnel.into_iter().map(RouteLwTunnelEncap::Xfrm).collect();
        self.message.attributes.push(RouteAttribute::Encap(encap));
        self
    }

    /// Sets the SRv6 local encapsulation (`encap seg6local`).
    #[cfg(not(target_os = "android"))]
    pub fn encap_seg6local(
        mut self,
        tunnel: Vec<RouteSeg6LocalTunnel>,
    ) -> Self {
        if tunnel.is_empty() {
            return self;
        }
        self.message
            .attributes
            .push(RouteAttribute::EncapType(RouteLwEncapType::Seg6Local));
        let encap: Vec<RouteLwTunnelEncap> = tunnel
            .into_iter()
            .map(RouteLwTunnelEncap::Seg6Local)
            .collect();
        self.message.attributes.push(RouteAttribute::Encap(encap));
        self
    }

    /// Sets the RPL encapsulation (`encap rpl`).
    #[cfg(not(target_os = "android"))]
    pub fn encap_rpl(mut self, tunnel: Vec<RouteRplIpTunnel>) -> Self {
        if tunnel.is_empty() {
            return self;
        }
        self.message
            .attributes
            .push(RouteAttribute::EncapType(RouteLwEncapType::Rpl));
        let encap: Vec<RouteLwTunnelEncap> =
            tunnel.into_iter().map(RouteLwTunnelEncap::Rpl).collect();
        self.message.attributes.push(RouteAttribute::Encap(encap));
        self
    }

    /// Sets the IOAM6 encapsulation (`encap ioam6`).
    #[cfg(not(target_os = "android"))]
    pub fn encap_ioam6(mut self, tunnel: Vec<RouteIoam6Tunnel>) -> Self {
        if tunnel.is_empty() {
            return self;
        }
        self.message
            .attributes
            .push(RouteAttribute::EncapType(RouteLwEncapType::Ioam6));
        let encap: Vec<RouteLwTunnelEncap> =
            tunnel.into_iter().map(RouteLwTunnelEncap::Ioam6).collect();
        self.message.attributes.push(RouteAttribute::Encap(encap));
        self
    }

    /// Sets multiple nexthop entries for the route.
    pub fn multipath(mut self, nexthops: Vec<RouteNextHop>) -> Self {
        self.message
            .attributes
            .push(RouteAttribute::MultiPath(nexthops));
        self
    }

    /// Sets the route priority (metric)
    pub fn priority(mut self, priority: u32) -> Self {
        self.message
            .attributes
            .push(RouteAttribute::Priority(priority));
        self
    }

    /// Sets route expiration time (`RTA_EXPIRES`) in seconds.
    pub fn expires(mut self, expires: u32) -> Self {
        self.message
            .attributes
            .push(RouteAttribute::Expires(expires));
        self
    }

    /// Sets the route realm (`RTA_FLOW`).
    pub fn realm(mut self, realm: RouteRealm) -> Self {
        self.message.attributes.push(RouteAttribute::Realm(realm));
        self
    }

    /// Sets the route nexthop ID (`RTA_NH_ID`).
    pub fn nhid(mut self, id: u32) -> Self {
        self.message.attributes.push(RouteAttribute::NhId(id));
        self
    }

    /// Enables or disables TTL propagation (`RTA_TTL_PROPAGATE`).
    pub fn ttl_propagate(mut self, value: bool) -> Self {
        let propagation = if value {
            RouteMplsTtlPropagation::Enabled
        } else {
            RouteMplsTtlPropagation::Disabled
        };
        self.message
            .attributes
            .push(RouteAttribute::TtlPropagate(propagation));
        self
    }

    /// Sets the route table ID.
    ///
    /// The default is [RouteHeader::RT_TABLE_UNSPEC]. Use `new_static()` to
    /// start with the main route table. Extended table IDs are sent in
    /// `RTA_TABLE`, which takes precedence over the table in the route header
    /// in the kernel. For those IDs the header table is therefore cleared.
    pub fn table_id(mut self, table: u32) -> Self {
        self.message
            .attributes
            .retain(|attribute| !matches!(attribute, RouteAttribute::Table(_)));
        if table > 255 {
            self.message.header.table = RouteHeader::RT_TABLE_UNSPEC;
            self.message.attributes.push(RouteAttribute::Table(table));
        } else {
            self.message.header.table = table as u8;
        }
        self
    }

    #[cfg(not(target_os = "android"))]
    /// Sets mark value on route.
    pub fn mark(mut self, mark: u32) -> Self {
        self.message.attributes.push(RouteAttribute::Mark(mark));
        self
    }

    /// Sets the route protocol.
    ///
    /// The default is [RouteProtocol::Unspec]. Use `new_static()` to start
    /// with [RouteProtocol::Static].
    pub fn protocol(mut self, protocol: RouteProtocol) -> Self {
        self.message.header.protocol = protocol;
        self
    }

    /// Sets the route scope.
    ///
    /// The default is [RouteScope::Universe]. `new_static()` also uses
    /// [RouteScope::Universe].
    pub fn scope(mut self, scope: RouteScope) -> Self {
        self.message.header.scope = scope;
        self
    }

    /// Sets the route kind.
    ///
    /// The default is [RouteType::Unspec]. Use `new_static()` to start with
    /// [RouteType::Unicast].
    pub fn kind(mut self, kind: RouteType) -> Self {
        self.message.header.kind = kind;
        self
    }

    /// Sets the route TOS (DS field).
    pub fn tos(mut self, tos: u8) -> Self {
        self.message.header.tos = tos;
        self
    }

    /// Marks the next hop as directly reachable (on-link).
    ///
    /// Indicates that the next hop is reachable without passing through a
    /// connected subnet.
    pub fn onlink(mut self) -> Self {
        self.message.header.flags.insert(RouteFlags::OnLink);
        self
    }

    /// Return a mutable reference to the request message.
    pub fn get_mut(&mut self) -> &mut RouteMessage {
        &mut self.message
    }

    pub fn build(self) -> RouteMessage {
        self.message
    }
}

impl RouteMessageBuilder<Ipv4Addr> {
    /// Create a neutral `RouteMessageBuilder` with
    /// [AddressFamily::Inet].
    ///
    /// The table, protocol, and kind remain unspecified. This is suitable for
    /// route dumps and lookups. Use `new_static()` for static route addition
    /// defaults.
    pub fn new() -> Self {
        let mut builder = Self::new_no_address_family();
        builder.get_mut().header.address_family = AddressFamily::Inet;
        builder
    }

    /// Create a `RouteMessageBuilder` with static IPv4 route addition
    /// defaults:
    ///  * table: [RouteHeader::RT_TABLE_MAIN]
    ///  * protocol: [RouteProtocol::Static]
    ///  * scope: [RouteScope::Universe]
    ///  * kind: [RouteType::Unicast]
    ///  * address_family: [AddressFamily::Inet]
    ///
    /// These defaults are intended for route addition.
    /// [`RouteHandle::lookup`](crate::RouteHandle::lookup) rejects messages
    /// containing these nonzero table, protocol, and kind values.
    pub fn new_static() -> Self {
        Self::new().with_static_defaults()
    }

    /// Sets the source address prefix.
    pub fn source_prefix(mut self, addr: Ipv4Addr, prefix_length: u8) -> Self {
        self.message.header.source_prefix_length = prefix_length;
        self.message
            .attributes
            .push(RouteAttribute::Source(RouteAddress::Inet(addr)));
        self
    }

    /// Sets the preferred source address.
    pub fn pref_source(mut self, addr: Ipv4Addr) -> Self {
        self.message
            .attributes
            .push(RouteAttribute::PrefSource(RouteAddress::Inet(addr)));
        self
    }

    /// Sets the destination address prefix.
    pub fn destination_prefix(
        mut self,
        addr: Ipv4Addr,
        prefix_length: u8,
    ) -> Self {
        self.message.header.destination_prefix_length = prefix_length;
        self.message
            .attributes
            .push(RouteAttribute::Destination(RouteAddress::Inet(addr)));
        self
    }

    /// Sets the gateway (via) address.
    pub fn gateway(mut self, addr: Ipv4Addr) -> Self {
        self.message
            .attributes
            .push(RouteAttribute::Gateway(RouteAddress::Inet(addr)));
        self
    }

    /// Sets the IPv6 gateway (via) address.
    pub fn via(mut self, addr: Ipv6Addr) -> Self {
        self.message
            .attributes
            .push(RouteAttribute::Via(RouteVia::Inet6(addr)));
        self
    }
}

impl Default for RouteMessageBuilder<Ipv4Addr> {
    fn default() -> Self {
        Self::new()
    }
}

impl RouteMessageBuilder<Ipv6Addr> {
    /// Create a neutral `RouteMessageBuilder` with
    /// [AddressFamily::Inet6].
    ///
    /// The table, protocol, and kind remain unspecified. This is suitable for
    /// route dumps and lookups. Use `new_static()` for static route addition
    /// defaults.
    pub fn new() -> Self {
        let mut builder = Self::new_no_address_family();
        builder.get_mut().header.address_family = AddressFamily::Inet6;
        builder
    }

    /// Create a `RouteMessageBuilder` with static IPv6 route addition
    /// defaults:
    ///  * table: [RouteHeader::RT_TABLE_MAIN]
    ///  * protocol: [RouteProtocol::Static]
    ///  * scope: [RouteScope::Universe]
    ///  * kind: [RouteType::Unicast]
    ///  * address_family: [AddressFamily::Inet6]
    ///
    /// These defaults are intended for route addition.
    /// [`RouteHandle::lookup`](crate::RouteHandle::lookup) rejects messages
    /// containing these nonzero table, protocol, and kind values.
    pub fn new_static() -> Self {
        Self::new().with_static_defaults()
    }

    /// Sets the source address prefix.
    pub fn source_prefix(mut self, addr: Ipv6Addr, prefix_length: u8) -> Self {
        self.message.header.source_prefix_length = prefix_length;
        self.message
            .attributes
            .push(RouteAttribute::Source(RouteAddress::Inet6(addr)));
        self
    }

    /// Sets the preferred source address.
    pub fn pref_source(mut self, addr: Ipv6Addr) -> Self {
        self.message
            .attributes
            .push(RouteAttribute::PrefSource(RouteAddress::Inet6(addr)));
        self
    }

    /// Sets the destination address prefix.
    pub fn destination_prefix(
        mut self,
        addr: Ipv6Addr,
        prefix_length: u8,
    ) -> Self {
        self.message.header.destination_prefix_length = prefix_length;
        self.message
            .attributes
            .push(RouteAttribute::Destination(RouteAddress::Inet6(addr)));
        self
    }

    /// Sets the gateway (via) address.
    pub fn gateway(mut self, addr: Ipv6Addr) -> Self {
        self.message
            .attributes
            .push(RouteAttribute::Gateway(RouteAddress::Inet6(addr)));
        self
    }
}

impl Default for RouteMessageBuilder<Ipv6Addr> {
    fn default() -> Self {
        Self::new()
    }
}

impl RouteMessageBuilder<IpAddr> {
    /// Create a neutral `RouteMessageBuilder`.
    ///
    /// The address family, table, protocol, and kind remain unspecified until
    /// they are set. Address setters infer the address family from their
    /// argument when it is still unspecified. They do not validate that later
    /// addresses match that family; use the typed builders for compile-time
    /// family checking.
    ///
    /// This is suitable for route dumps and lookups. Use `new_static()` for
    /// static route addition defaults.
    pub fn new() -> Self {
        Self::new_no_address_family()
    }

    /// Create a `RouteMessageBuilder` with static route addition defaults:
    ///  * table: [RouteHeader::RT_TABLE_MAIN]
    ///  * protocol: [RouteProtocol::Static]
    ///  * scope: [RouteScope::Universe]
    ///  * kind: [RouteType::Unicast]
    ///
    /// The address family remains [AddressFamily::Unspec] until an address is
    /// supplied. These defaults are intended for route addition.
    /// [`RouteHandle::lookup`](crate::RouteHandle::lookup) rejects messages
    /// containing these nonzero table, protocol, and kind values.
    pub fn new_static() -> Self {
        Self::new().with_static_defaults()
    }

    /// Sets the source address prefix.
    ///
    /// The address family is inferred from `addr` when it is still
    /// unspecified. The prefix length is not validated.
    pub fn source_prefix(mut self, addr: IpAddr, prefix_length: u8) -> Self {
        self.set_address_family_from_ip_addr(addr);
        self.message.header.source_prefix_length = prefix_length;
        self.message
            .attributes
            .push(RouteAttribute::Source(addr.into()));
        self
    }

    /// Sets the preferred source address.
    ///
    /// The address family is inferred from `addr` when it is still
    /// unspecified.
    pub fn pref_source(mut self, addr: IpAddr) -> Self {
        self.set_address_family_from_ip_addr(addr);
        self.message
            .attributes
            .push(RouteAttribute::PrefSource(addr.into()));
        self
    }

    /// Sets the destination address prefix.
    ///
    /// The address family is inferred from `addr` when it is still
    /// unspecified. The prefix length is not validated.
    pub fn destination_prefix(
        mut self,
        addr: IpAddr,
        prefix_length: u8,
    ) -> Self {
        self.set_address_family_from_ip_addr(addr);
        self.message.header.destination_prefix_length = prefix_length;
        self.message
            .attributes
            .push(RouteAttribute::Destination(addr.into()));
        self
    }

    /// Sets the gateway (via) address.
    ///
    /// The address family is inferred from `addr` when it is still
    /// unspecified. A gateway whose family differs from the route family is
    /// encoded as `RTA_VIA`.
    pub fn gateway(mut self, addr: IpAddr) -> Self {
        self.set_address_family_from_ip_addr(addr);
        self.message
            .attributes
            .push(gateway_attribute(self.message.header.address_family, addr));
        self
    }

    /// If it is not set already, set the address family based on the
    /// given IP address. This is a no-op if the address family is already
    /// set.
    fn set_address_family_from_ip_addr(&mut self, addr: IpAddr) {
        if self.message.header.address_family != AddressFamily::Unspec {
            return;
        }
        if addr.is_ipv4() {
            self.message.header.address_family = AddressFamily::Inet;
        } else {
            self.message.header.address_family = AddressFamily::Inet6;
        }
    }
}

impl Default for RouteMessageBuilder<IpAddr> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(all(not(target_os = "android"), not(target_os = "freebsd")))]
impl RouteMessageBuilder<MplsLabel> {
    /// Create a neutral `RouteMessageBuilder` with [AddressFamily::Mpls].
    ///
    /// The table, protocol, and kind remain unspecified. This is suitable for
    /// route dumps and lookups. Use `new_static()` for static route addition
    /// defaults.
    pub fn new() -> Self {
        let mut builder = Self::new_no_address_family();
        builder.get_mut().header.address_family = AddressFamily::Mpls;
        builder
    }

    /// Create a `RouteMessageBuilder` with static MPLS route addition
    /// defaults:
    ///  * table: [RouteHeader::RT_TABLE_MAIN]
    ///  * protocol: [RouteProtocol::Static]
    ///  * scope: [RouteScope::Universe]
    ///  * kind: [RouteType::Unicast]
    ///  * address_family: [AddressFamily::Mpls]
    ///
    /// These defaults are intended for route addition.
    /// [`RouteHandle::lookup`](crate::RouteHandle::lookup) rejects messages
    /// containing these nonzero table, protocol, and kind values.
    pub fn new_static() -> Self {
        Self::new().with_static_defaults()
    }

    #[cfg(not(target_os = "android"))]
    /// Sets the destination MPLS label.
    pub fn label(mut self, label: MplsLabel) -> Self {
        self.message.header.address_family = AddressFamily::Mpls;
        self.message.header.destination_prefix_length = 20;
        self.message
            .attributes
            .push(RouteAttribute::Destination(RouteAddress::Mpls(label)));
        self
    }

    /// Sets the gateway (via) address.
    pub fn via(mut self, addr: IpAddr) -> Self {
        self.message
            .attributes
            .push(RouteAttribute::Via(addr.into()));
        self
    }
}
#[cfg(all(not(target_os = "android"), not(target_os = "freebsd")))]
impl Default for RouteMessageBuilder<MplsLabel> {
    fn default() -> Self {
        Self::new()
    }
}

pub(crate) fn apply_static_defaults(message: &mut RouteMessage) {
    if message.header.table == RouteHeader::RT_TABLE_UNSPEC
        && !message
            .attributes
            .iter()
            .any(|attribute| matches!(attribute, RouteAttribute::Table(_)))
    {
        message.header.table = RouteHeader::RT_TABLE_MAIN;
    }
    if message.header.protocol == RouteProtocol::Unspec {
        message.header.protocol = RouteProtocol::Static;
    }
    if message.header.kind == RouteType::Unspec {
        message.header.kind = RouteType::Unicast;
    }
}

fn gateway_attribute(
    address_family: AddressFamily,
    address: IpAddr,
) -> RouteAttribute {
    match (address_family, address) {
        (AddressFamily::Inet, IpAddr::V4(_))
        | (AddressFamily::Inet6, IpAddr::V6(_)) => {
            RouteAttribute::Gateway(address.into())
        }
        _ => RouteAttribute::Via(address.into()),
    }
}

fn nexthop_gateway_attribute(
    address_family: AddressFamily,
    address: IpAddr,
) -> RouteNextHopAttribute {
    match (address_family, address) {
        (AddressFamily::Inet, IpAddr::V4(_))
        | (AddressFamily::Inet6, IpAddr::V6(_)) => {
            RouteNextHopAttribute::Gateway(address.into())
        }
        _ => RouteNextHopAttribute::Via(address.into()),
    }
}

impl RouteNextHopBuilder {
    /// Create default RouteNexthop for a route with the given address family.
    ///
    /// The family selects whether [`Self::via`] uses `RTA_GATEWAY` for a
    /// matching address or `RTA_VIA` for a cross-family address.
    pub fn new(address_family: AddressFamily) -> Self {
        Self {
            address_family,
            nexthop: Default::default(),
        }
    }

    /// Create IPv4 RouteNexthop
    pub fn new_ipv4() -> Self {
        Self {
            address_family: AddressFamily::Inet,
            nexthop: Default::default(),
        }
    }

    /// Create IPv6 RouteNexthop
    pub fn new_ipv6() -> Self {
        Self {
            address_family: AddressFamily::Inet6,
            nexthop: Default::default(),
        }
    }

    /// Sets the nexthop interface index.
    pub fn interface(mut self, ifindex: u32) -> Self {
        self.nexthop.interface_index = ifindex;
        self
    }

    /// Sets the nexthop (via) address.
    ///
    /// A gateway whose family differs from the nexthop family is encoded as
    /// `RTA_VIA`.
    pub fn via(mut self, addr: IpAddr) -> Self {
        self.nexthop
            .attributes
            .push(nexthop_gateway_attribute(self.address_family, addr));
        self
    }

    /// Marks the nexthop as directly reachable (on-link).
    ///
    /// Indicates that the nexthop is reachable without passing through a
    /// connected subnet.
    pub fn onlink(mut self) -> Self {
        self.nexthop.flags.insert(RouteNextHopFlags::OnLink);
        self
    }

    /// Sets the nexthop MPLS encapsulation labels.
    #[cfg(all(not(target_os = "android"), not(target_os = "freebsd")))]
    pub fn mpls(mut self, labels: Vec<MplsLabel>) -> Self {
        if labels.is_empty() {
            return self;
        }
        if self.address_family == AddressFamily::Mpls {
            self.nexthop
                .attributes
                .push(RouteNextHopAttribute::NewDestinationLabels(labels));
        } else {
            self.nexthop
                .attributes
                .push(RouteNextHopAttribute::EncapType(RouteLwEncapType::Mpls));
            let encap = RouteLwTunnelEncap::Mpls(
                RouteMplsIpTunnel::Destination(labels),
            );
            self.nexthop
                .attributes
                .push(RouteNextHopAttribute::Encap(vec![encap]));
        }
        self
    }

    /// Sets the nexthop SRv6 encapsulation mode and segments.
    #[cfg(not(target_os = "android"))]
    pub fn seg6(mut self, mode: Seg6Mode, segments: Vec<Ipv6Addr>) -> Self {
        if segments.is_empty() {
            return self;
        }

        let mut header = Seg6Header::default();
        header.mode = mode;
        header.segments_left =
            u8::try_from(segments.len() - 1).unwrap_or(u8::MAX);
        header.segments = segments;

        self.nexthop
            .attributes
            .push(RouteNextHopAttribute::EncapType(RouteLwEncapType::Seg6));
        let encap = RouteLwTunnelEncap::Seg6(RouteSeg6IpTunnel::Seg6(header));
        self.nexthop
            .attributes
            .push(RouteNextHopAttribute::Encap(vec![encap]));

        self
    }

    /// Set the nexthop weight
    ///
    /// Equal to `weight` property in `ip route`, but please be advised the
    /// number shown in `ip route` command has plus 1. Meaning kernel has
    /// `weight 0`, but `ip route` shows as `weight 1`. This function is using
    /// kernel number from range of 0 to 255.
    pub fn weight(mut self, weight: u8) -> Self {
        self.nexthop.hops = weight;
        self
    }

    /// Marks the nexthop as pervasive when `value` is true, and removes the
    /// flag otherwise.
    ///
    /// Indicates that the gateway needs a recursive lookup, equivalent to
    /// the `pervasive` nexthop flag in `ip route`.
    pub fn pervasive(mut self, value: bool) -> Self {
        self.nexthop.flags.set(RouteNextHopFlags::Pervasive, value);
        self
    }

    /// Set flags for next hop
    pub fn flags(mut self, flags: RouteNextHopFlags) -> Self {
        self.nexthop.flags = flags;
        self
    }

    pub fn build(self) -> RouteNextHop {
        self.nexthop
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_ipv4_builder_is_operation_neutral() {
        let message = RouteMessageBuilder::<Ipv4Addr>::new().build();

        assert_eq!(message.header.address_family, AddressFamily::Inet);
        assert_eq!(message.header.table, RouteHeader::RT_TABLE_UNSPEC);
        assert_eq!(message.header.protocol, RouteProtocol::Unspec);
        assert_eq!(message.header.scope, RouteScope::Universe);
        assert_eq!(message.header.kind, RouteType::Unspec);
    }

    #[test]
    fn new_static_ipv4_builder_sets_route_add_defaults() {
        let message = RouteMessageBuilder::<Ipv4Addr>::new_static().build();

        assert_eq!(message.header.address_family, AddressFamily::Inet);
        assert_eq!(message.header.table, RouteHeader::RT_TABLE_MAIN);
        assert_eq!(message.header.protocol, RouteProtocol::Static);
        assert_eq!(message.header.scope, RouteScope::Universe);
        assert_eq!(message.header.kind, RouteType::Unicast);
    }

    #[test]
    fn static_defaults_preserve_explicit_values() {
        let mut message = RouteMessage::default();
        message.header.table = 100;
        message.header.protocol = RouteProtocol::Boot;
        message.header.kind = RouteType::BlackHole;

        apply_static_defaults(&mut message);

        assert_eq!(message.header.table, 100);
        assert_eq!(message.header.protocol, RouteProtocol::Boot);
        assert_eq!(message.header.scope, RouteScope::Universe);
        assert_eq!(message.header.kind, RouteType::BlackHole);
    }

    #[test]
    fn static_defaults_preserve_rta_table() {
        let mut message = RouteMessage::default();
        message.attributes.push(RouteAttribute::Table(300));

        apply_static_defaults(&mut message);

        assert_eq!(message.header.table, RouteHeader::RT_TABLE_UNSPEC);
        assert_eq!(message.attributes, vec![RouteAttribute::Table(300)]);
        assert_eq!(message.header.protocol, RouteProtocol::Static);
        assert_eq!(message.header.kind, RouteType::Unicast);
    }

    #[test]
    fn compact_table_id_uses_header_and_clears_extended_attribute() {
        let message = RouteMessageBuilder::<Ipv4Addr>::new()
            .table_id(256)
            .table_id(255)
            .build();

        assert_eq!(message.header.table, 255);
        assert_eq!(message.attributes, vec![]);
    }

    #[test]
    fn first_extended_table_id_clears_header_and_uses_attribute() {
        let message =
            RouteMessageBuilder::<Ipv4Addr>::new().table_id(256).build();

        assert_eq!(message.header.table, RouteHeader::RT_TABLE_UNSPEC);
        assert_eq!(message.attributes, vec![RouteAttribute::Table(256)]);
    }

    #[test]
    fn extended_table_id_clears_header_and_replaces_previous_value() {
        let message = RouteMessageBuilder::<Ipv4Addr>::new()
            .table_id(100)
            .table_id(500)
            .table_id(u32::MAX)
            .build();

        assert_eq!(message.header.table, RouteHeader::RT_TABLE_UNSPEC);
        assert_eq!(message.attributes, vec![RouteAttribute::Table(u32::MAX)]);
    }

    #[cfg(not(target_os = "android"))]
    #[test]
    fn seg6_builders_set_segments_left_to_last_segment() {
        let segments = vec![
            Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1),
            Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 2),
        ];
        let message = RouteMessageBuilder::<Ipv6Addr>::new()
            .output_seg6(Seg6Mode::Encap, segments.clone())
            .build();
        let header = message
            .attributes
            .iter()
            .find_map(|attribute| match attribute {
                RouteAttribute::Encap(encap) => {
                    encap.iter().find_map(|encap| match encap {
                        RouteLwTunnelEncap::Seg6(RouteSeg6IpTunnel::Seg6(
                            header,
                        )) => Some(header),
                        _ => None,
                    })
                }
                _ => None,
            })
            .expect("missing SRv6 header");
        assert_eq!(header.segments_left, 1);
        assert_eq!(header.segments, segments);

        let nexthop = RouteNextHopBuilder::new_ipv6()
            .seg6(Seg6Mode::Encap, segments.clone())
            .build();
        let header = nexthop
            .attributes
            .iter()
            .find_map(|attribute| match attribute {
                RouteNextHopAttribute::Encap(encap) => {
                    encap.iter().find_map(|encap| match encap {
                        RouteLwTunnelEncap::Seg6(RouteSeg6IpTunnel::Seg6(
                            header,
                        )) => Some(header),
                        _ => None,
                    })
                }
                _ => None,
            })
            .expect("missing SRv6 header");
        assert_eq!(header.segments_left, 1);
        assert_eq!(header.segments, segments);
    }

    #[test]
    fn runtime_builder_matches_concrete_builders() {
        let address_v4 = Ipv4Addr::new(192, 0, 2, 1);
        let runtime_v4 = RouteMessageBuilder::<IpAddr>::new()
            .source_prefix(address_v4.into(), 24)
            .destination_prefix(address_v4.into(), 24)
            .pref_source(address_v4.into())
            .gateway(address_v4.into())
            .build();
        let concrete_v4 = RouteMessageBuilder::<Ipv4Addr>::new()
            .source_prefix(address_v4, 24)
            .destination_prefix(address_v4, 24)
            .pref_source(address_v4)
            .gateway(address_v4)
            .build();
        assert_eq!(runtime_v4, concrete_v4);

        let address_v6 = Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1);
        let runtime_v6 = RouteMessageBuilder::<IpAddr>::new()
            .source_prefix(address_v6.into(), 64)
            .destination_prefix(address_v6.into(), 64)
            .pref_source(address_v6.into())
            .gateway(address_v6.into())
            .build();
        let concrete_v6 = RouteMessageBuilder::<Ipv6Addr>::new()
            .source_prefix(address_v6, 64)
            .destination_prefix(address_v6, 64)
            .pref_source(address_v6)
            .gateway(address_v6)
            .build();
        assert_eq!(runtime_v6, concrete_v6);
    }

    #[test]
    fn runtime_builder_infers_family_from_gateway() {
        let address = Ipv4Addr::new(198, 51, 100, 1);
        let message = RouteMessageBuilder::<IpAddr>::new()
            .gateway(address.into())
            .build();

        assert_eq!(message.header.address_family, AddressFamily::Inet);
        assert_eq!(
            message.attributes,
            vec![RouteAttribute::Gateway(RouteAddress::Inet(address))]
        );
    }

    #[test]
    fn nexthop_via_encodes_matching_and_cross_family_gateways() {
        let address_v4 = Ipv4Addr::new(192, 0, 2, 1);
        let address_v6 = Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1);

        let nexthop = RouteNextHopBuilder::new_ipv4()
            .via(address_v4.into())
            .build();
        assert_eq!(
            nexthop.attributes,
            vec![RouteNextHopAttribute::Gateway(RouteAddress::Inet(
                address_v4
            ))]
        );

        let nexthop = RouteNextHopBuilder::new_ipv4()
            .via(address_v6.into())
            .build();
        assert_eq!(
            nexthop.attributes,
            vec![RouteNextHopAttribute::Via(RouteVia::Inet6(address_v6))]
        );

        let nexthop = RouteNextHopBuilder::new_ipv6()
            .via(address_v6.into())
            .build();
        assert_eq!(
            nexthop.attributes,
            vec![RouteNextHopAttribute::Gateway(RouteAddress::Inet6(
                address_v6
            ))]
        );

        let nexthop = RouteNextHopBuilder::new_ipv6()
            .via(address_v4.into())
            .build();
        assert_eq!(
            nexthop.attributes,
            vec![RouteNextHopAttribute::Via(RouteVia::Inet(address_v4))]
        );
    }
}
