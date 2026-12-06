// SPDX-License-Identifier: MIT

use std::{
    marker::PhantomData,
    net::{Ipv4Addr, Ipv6Addr},
};

use netlink_packet_route::{
    route::{RouteHeader, RouteProtocol, RouteRealm},
    rule::{RuleAction, RuleAttribute, RuleMessage},
    AddressFamily,
};

/// Helper struct for building [RuleMessage].
#[derive(Debug, Clone)]
#[must_use]
pub struct RuleMessageBuilder<T> {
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

    /// Sets the input interface name.
    pub fn input_interface(mut self, ifname: impl Into<String>) -> Self {
        self.message
            .attributes
            .push(RuleAttribute::Iifname(ifname.into()));
        self
    }

    /// Sets the output interface name.
    pub fn output_interface(mut self, ifname: impl Into<String>) -> Self {
        self.message
            .attributes
            .push(RuleAttribute::Oifname(ifname.into()));
        self
    }

    /// Sets the rule table ID.
    ///
    /// Default is main rule table.
    pub fn table_id(mut self, table: u32) -> Self {
        if table > 255 {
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

    /// Match rules by the L3 master device.
    pub fn l3mdev(mut self, value: bool) -> Self {
        self.message.attributes.push(RuleAttribute::L3MDev(value));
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
        self.message.header.src_len = prefix_length;
        self.message
            .attributes
            .push(RuleAttribute::Source(addr.into()));
        self
    }

    /// Sets the destination address prefix.
    pub fn destination_prefix(
        mut self,
        addr: Ipv4Addr,
        prefix_length: u8,
    ) -> Self {
        self.message.header.dst_len = prefix_length;
        self.message
            .attributes
            .push(RuleAttribute::Destination(addr.into()));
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
        self.message.header.src_len = prefix_length;
        self.message
            .attributes
            .push(RuleAttribute::Source(addr.into()));
        self
    }

    /// Sets the destination address prefix.
    pub fn destination_prefix(
        mut self,
        addr: Ipv6Addr,
        prefix_length: u8,
    ) -> Self {
        self.message.header.dst_len = prefix_length;
        self.message
            .attributes
            .push(RuleAttribute::Destination(addr.into()));
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_rule_looks_up_the_main_table() {
        let message = RuleMessageBuilder::<Ipv4Addr>::new().build();

        assert_eq!(message.header.action, RuleAction::ToTable);
        assert_eq!(message.header.table, RouteHeader::RT_TABLE_MAIN);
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
                RuleAttribute::L3MDev(true),
                RuleAttribute::TunId(42),
                RuleAttribute::Realm(realm),
            ]
        );
    }
}
