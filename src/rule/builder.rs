// SPDX-License-Identifier: MIT

use std::{
    marker::PhantomData,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
};

use netlink_packet_route::{
    route::{RouteHeader, RouteProtocol, RouteRealm},
    rule::{
        RuleAction, RuleAttribute, RuleMessage, RulePortRange, RuleUidRange,
    },
    AddressFamily, IpProtocol,
};

/// Helper struct for building [RuleMessage].
#[derive(Debug, Clone)]
#[must_use]
pub struct RuleMessageBuilder<T = IpAddr> {
    message: RuleMessage,
    _phantom: PhantomData<T>,
}

impl<T> RuleMessageBuilder<T> {
    /// Create a new [RuleMessageBuilder] without specifying the address
    /// family.
    fn new_no_address_family() -> Self {
        let mut message = RuleMessage::default();

        message.header.table = RouteHeader::RT_TABLE_MAIN;
        message.header.action = RuleAction::ToTable;

        RuleMessageBuilder {
            message,
            _phantom: PhantomData,
        }
    }

    fn set_source_prefix(&mut self, addr: IpAddr, prefix_length: u8) {
        self.message.header.src_len = prefix_length;
        self.message.attributes.push(RuleAttribute::Source(addr));
    }

    fn set_destination_prefix(&mut self, addr: IpAddr, prefix_length: u8) {
        self.message.header.dst_len = prefix_length;
        self.message
            .attributes
            .push(RuleAttribute::Destination(addr));
    }

    /// Sets the input interface name.
    pub fn input_interface(mut self, ifname: impl Into<String>) -> Self {
        self.message
            .attributes
            .push(RuleAttribute::IifName(ifname.into()));
        self
    }

    /// Sets the output interface name.
    pub fn output_interface(mut self, ifname: impl Into<String>) -> Self {
        self.message
            .attributes
            .push(RuleAttribute::OifName(ifname.into()));
        self
    }

    /// Sets the rule table ID.
    ///
    /// The default is the main rule table. Extended table IDs are sent in
    /// `FRA_TABLE`, which takes precedence over the table in the rule header
    /// in the kernel. For those IDs the header table is therefore cleared.
    pub fn table_id(mut self, table: u32) -> Self {
        self.message
            .attributes
            .retain(|attribute| !matches!(attribute, RuleAttribute::Table(_)));
        if table > 255 {
            self.message.header.table = RouteHeader::RT_TABLE_UNSPEC;
            self.message.attributes.push(RuleAttribute::Table(table));
        } else {
            self.message.header.table = table as u8;
        }
        self
    }

    /// Set the tos.
    pub fn tos(mut self, tos: u8) -> Self {
        self.message.header.tos = tos;
        self
    }

    /// Set action.
    pub fn action(mut self, action: RuleAction) -> Self {
        self.message.header.action = action;
        self
    }

    /// Set the priority.
    pub fn priority(mut self, priority: u32) -> Self {
        self.message
            .attributes
            .push(RuleAttribute::Priority(priority));
        self
    }

    /// Set the fwmark
    pub fn fw_mark(mut self, fw_mark: u32) -> Self {
        self.message.attributes.push(RuleAttribute::FwMark(fw_mark));
        self
    }

    /// Set the fwmark mask.
    pub fn fw_mask(mut self, fw_mask: u32) -> Self {
        self.message.attributes.push(RuleAttribute::FwMask(fw_mask));
        self
    }

    /// Suppress the interface group for the rule lookup.
    pub fn suppress_if_group(mut self, group: u32) -> Self {
        self.message
            .attributes
            .push(RuleAttribute::SuppressIfGroup(group));
        self
    }

    /// Suppress the prefix length for the rule lookup.
    pub fn suppress_prefix_len(mut self, prefix_length: u32) -> Self {
        self.message
            .attributes
            .push(RuleAttribute::SuppressPrefixLen(prefix_length));
        self
    }

    /// Set the priority of the rule to jump to.
    ///
    /// The rule action must also be set to [`RuleAction::Goto`].
    pub fn goto(mut self, priority: u32) -> Self {
        self.message.attributes.push(RuleAttribute::Goto(priority));
        self
    }

    /// Set the rule protocol.
    ///
    /// This is the `FRA_PROTOCOL` attribute, not the IP protocol selector.
    pub fn protocol(mut self, protocol: RouteProtocol) -> Self {
        self.message
            .attributes
            .push(RuleAttribute::Protocol(protocol));
        self
    }

    /// Sets the IP protocol (`FRA_IP_PROTO`) selector.
    pub fn ip_protocol(mut self, protocol: IpProtocol) -> Self {
        self.message
            .attributes
            .push(RuleAttribute::IpProtocol(protocol));
        self
    }

    /// Sets the source port range (`FRA_SPORT_RANGE`) selector.
    pub fn source_port_range(mut self, range: RulePortRange) -> Self {
        self.message
            .attributes
            .push(RuleAttribute::SourcePortRange(range));
        self
    }

    /// Sets the destination port range (`FRA_DPORT_RANGE`) selector.
    pub fn destination_port_range(mut self, range: RulePortRange) -> Self {
        self.message
            .attributes
            .push(RuleAttribute::DestinationPortRange(range));
        self
    }

    /// Sets the user ID range (`FRA_UID_RANGE`) selector.
    pub fn uid_range(mut self, range: RuleUidRange) -> Self {
        self.message.attributes.push(RuleAttribute::UidRange(range));
        self
    }

    /// Match rules by the L3 master device.
    ///
    /// Passing `false` removes a previously set L3 master device match.
    pub fn l3mdev(mut self, value: bool) -> Self {
        self.message
            .attributes
            .retain(|attribute| !matches!(attribute, RuleAttribute::L3MDev));
        if value {
            self.message.attributes.push(RuleAttribute::L3MDev);
        }
        self
    }

    /// Set the tunnel ID.
    pub fn tun_id(mut self, tun_id: u64) -> Self {
        self.message.attributes.push(RuleAttribute::TunId(tun_id));
        self
    }

    /// Set the IPv4 route realm.
    pub fn realm(mut self, realm: RouteRealm) -> Self {
        self.message.attributes.push(RuleAttribute::Realm(realm));
        self
    }

    /// Return a mutable reference to the message being built.
    pub fn get_mut(&mut self) -> &mut RuleMessage {
        &mut self.message
    }

    /// Append an arbitrary [RuleAttribute].
    pub fn append_attribute(mut self, attribute: RuleAttribute) -> Self {
        self.message.attributes.push(attribute);
        self
    }

    /// Builds [RuleMessage].
    pub fn build(self) -> RuleMessage {
        self.message
    }
}

impl Default for RuleMessageBuilder<()> {
    fn default() -> Self {
        Self::new()
    }
}

impl RuleMessageBuilder<()> {
    /// Create a new [RuleMessageBuilder] without specifying the address
    /// family.
    ///
    /// The default action is [`RuleAction::ToTable`] and the default table
    /// is the main table.
    pub fn new() -> Self {
        Self::new_no_address_family()
    }
}

impl Default for RuleMessageBuilder<IpAddr> {
    fn default() -> Self {
        Self::new()
    }
}

impl RuleMessageBuilder<IpAddr> {
    /// Create a new [RuleMessageBuilder] whose address family is selected
    /// from the address passed to [`Self::source_prefix`] or
    /// [`Self::destination_prefix`].
    ///
    /// The family remains [AddressFamily::Unspec] until one of those methods
    /// is called.
    ///
    /// The family is inferred from the first source or destination prefix and
    /// is not validated against later prefixes. Use a
    /// `RuleMessageBuilder<Ipv4Addr>` or `RuleMessageBuilder<Ipv6Addr>` when
    /// compile-time family checking is required.
    pub fn new() -> Self {
        Self::new_no_address_family()
    }

    /// Sets the source address prefix.
    ///
    /// The address family is inferred from `addr` when it is still
    /// unspecified. The prefix length is not validated.
    pub fn source_prefix(mut self, addr: IpAddr, prefix_length: u8) -> Self {
        self.set_address_family_from_ip_addr(addr);
        self.set_source_prefix(addr, prefix_length);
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
        self.set_destination_prefix(addr, prefix_length);
        self
    }

    /// Set the address family from the given IP address if it has not been
    /// set already. Later addresses are not checked against this family; use
    /// a typed builder for compile-time family checking.
    fn set_address_family_from_ip_addr(&mut self, addr: IpAddr) {
        if self.message.header.family != AddressFamily::Unspec {
            return;
        }
        self.message.header.family = if addr.is_ipv4() {
            AddressFamily::Inet
        } else {
            AddressFamily::Inet6
        };
    }
}

impl Default for RuleMessageBuilder<Ipv4Addr> {
    fn default() -> Self {
        Self::new()
    }
}

impl RuleMessageBuilder<Ipv4Addr> {
    /// Create a new [RuleMessageBuilder] for IPv4 rules.
    pub fn new() -> Self {
        let mut builder = Self::new_no_address_family();
        builder.message.header.family = AddressFamily::Inet;
        builder
    }

    /// Sets the source address prefix.
    pub fn source_prefix(mut self, addr: Ipv4Addr, prefix_length: u8) -> Self {
        self.set_source_prefix(addr.into(), prefix_length);
        self
    }

    /// Sets the destination address prefix.
    pub fn destination_prefix(
        mut self,
        addr: Ipv4Addr,
        prefix_length: u8,
    ) -> Self {
        self.set_destination_prefix(addr.into(), prefix_length);
        self
    }
}

impl Default for RuleMessageBuilder<Ipv6Addr> {
    fn default() -> Self {
        Self::new()
    }
}

impl RuleMessageBuilder<Ipv6Addr> {
    /// Create a new [RuleMessageBuilder] for IPv6 rules.
    pub fn new() -> Self {
        let mut builder = Self::new_no_address_family();
        builder.message.header.family = AddressFamily::Inet6;
        builder
    }

    /// Sets the source address prefix.
    pub fn source_prefix(mut self, addr: Ipv6Addr, prefix_length: u8) -> Self {
        self.set_source_prefix(addr.into(), prefix_length);
        self
    }

    /// Sets the destination address prefix.
    pub fn destination_prefix(
        mut self,
        addr: Ipv6Addr,
        prefix_length: u8,
    ) -> Self {
        self.set_destination_prefix(addr.into(), prefix_length);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_runtime_builder_matches_concrete(
        address: IpAddr,
        prefix_length: u8,
    ) {
        let runtime = RuleMessageBuilder::<IpAddr>::new()
            .source_prefix(address, prefix_length)
            .destination_prefix(address, prefix_length)
            .build();
        let concrete = match address {
            IpAddr::V4(address) => RuleMessageBuilder::<Ipv4Addr>::new()
                .source_prefix(address, prefix_length)
                .destination_prefix(address, prefix_length)
                .build(),
            IpAddr::V6(address) => RuleMessageBuilder::<Ipv6Addr>::new()
                .source_prefix(address, prefix_length)
                .destination_prefix(address, prefix_length)
                .build(),
        };

        assert_eq!(runtime, concrete);
    }

    #[test]
    fn default_rule_looks_up_the_main_table() {
        let message = RuleMessageBuilder::<Ipv4Addr>::new().build();

        assert_eq!(message.header.action, RuleAction::ToTable);
        assert_eq!(message.header.table, RouteHeader::RT_TABLE_MAIN);
    }

    #[test]
    fn runtime_builder_matches_concrete_builders() {
        for (address, prefix_length) in [
            (Ipv4Addr::new(192, 0, 2, 1).into(), 24),
            (Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1).into(), 64),
        ] {
            assert_runtime_builder_matches_concrete(address, prefix_length);
        }
    }

    #[test]
    fn runtime_builder_infers_family_from_destination() {
        let address = Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1);
        let builder: RuleMessageBuilder = RuleMessageBuilder::default();
        let message = builder.destination_prefix(address.into(), 64).build();

        assert_eq!(message.header.family, AddressFamily::Inet6);
        assert_eq!(message.header.dst_len, 64);
    }

    #[test]
    fn common_attributes_are_added_to_message() {
        let realm = RouteRealm::new(1, 2);
        let message = RuleMessageBuilder::<Ipv4Addr>::new()
            .fw_mask(0xff00)
            .suppress_if_group(3)
            .suppress_prefix_len(0)
            .goto(1000)
            .protocol(RouteProtocol::Static)
            .ip_protocol(IpProtocol::Tcp)
            .source_port_range(RulePortRange::new(80, 8080))
            .destination_port_range(RulePortRange::new(443, 444))
            .uid_range(RuleUidRange::new(1000, 1999))
            .l3mdev(true)
            .tun_id(42)
            .realm(realm)
            .build();

        assert_eq!(
            message.attributes,
            vec![
                RuleAttribute::FwMask(0xff00),
                RuleAttribute::SuppressIfGroup(3),
                RuleAttribute::SuppressPrefixLen(0),
                RuleAttribute::Goto(1000),
                RuleAttribute::Protocol(RouteProtocol::Static),
                RuleAttribute::IpProtocol(IpProtocol::Tcp),
                RuleAttribute::SourcePortRange(RulePortRange::new(80, 8080)),
                RuleAttribute::DestinationPortRange(RulePortRange::new(
                    443, 444
                )),
                RuleAttribute::UidRange(RuleUidRange::new(1000, 1999)),
                RuleAttribute::L3MDev,
                RuleAttribute::TunId(42),
                RuleAttribute::Realm(realm),
            ]
        );
    }

    #[test]
    fn l3mdev_false_removes_existing_match() {
        let message = RuleMessageBuilder::<Ipv4Addr>::new()
            .l3mdev(true)
            .l3mdev(false)
            .build();

        assert_eq!(message.attributes, vec![]);
    }

    #[test]
    fn compact_table_id_uses_header_and_clears_extended_attribute() {
        let message = RuleMessageBuilder::<Ipv4Addr>::new()
            .table_id(256)
            .table_id(255)
            .build();

        assert_eq!(message.header.table, 255);
        assert_eq!(message.attributes, vec![]);
    }

    #[test]
    fn first_extended_table_id_clears_header_and_uses_attribute() {
        let message =
            RuleMessageBuilder::<Ipv4Addr>::new().table_id(256).build();

        assert_eq!(message.header.table, RouteHeader::RT_TABLE_UNSPEC);
        assert_eq!(message.attributes, vec![RuleAttribute::Table(256)]);
    }

    #[test]
    fn extended_table_id_clears_header_and_replaces_previous_value() {
        let message = RuleMessageBuilder::<Ipv4Addr>::new()
            .table_id(100)
            .table_id(500)
            .table_id(u32::MAX)
            .build();

        assert_eq!(message.header.table, RouteHeader::RT_TABLE_UNSPEC);
        assert_eq!(message.attributes, vec![RuleAttribute::Table(u32::MAX)]);
    }
}
