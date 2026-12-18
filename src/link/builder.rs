// SPDX-License-Identifier: MIT

use std::os::fd::RawFd;

use crate::packet_route::{
    link::{
        InfoData, InfoKind, InfoPortData, InfoPortKind, LinkAttribute,
        LinkFlags, LinkHeader, LinkInfo, LinkMessage, Prop, State,
    },
    AddressFamily,
};

/// Generic interface without interface type
/// Could be used to match interface by interface name or index.
/// Example on attaching a interface to controller
/// ```no_run
/// use rtnetlink::{new_connection, LinkUnspec};
///
/// #[tokio::main]
/// async fn main() -> Result<(), String> {
///     let (connection, handle, _) = new_connection().unwrap();
///     tokio::spawn(connection);
///
///     let controller_index = 63u32;
///
///     handle
///         .link()
///         .set(
///             LinkUnspec::new_with_name("my-nic")
///                 .controller(controller_index)
///                 .build(),
///         )
///         .execute()
///         .await
///         .map_err(|e| format!("{e}"))
/// }
/// ```
#[derive(Clone, Default, Debug)]
#[non_exhaustive]
pub struct LinkUnspec;

impl LinkUnspec {
    /// Equal to `LinkMessageBuilder::<LinkUnspec>::default().ifindex()`
    pub fn new_with_ifindex(ifindex: u32) -> LinkMessageBuilder<Self> {
        LinkMessageBuilder::<LinkUnspec>::default().ifindex(ifindex)
    }

    /// Equal to `LinkMessageBuilder::<LinkUnspec>::default().name()`
    pub fn new_with_name(name: impl Into<String>) -> LinkMessageBuilder<Self> {
        LinkMessageBuilder::<LinkUnspec>::default().name(name)
    }
}

#[derive(Debug, Clone)]
/// Helper struct for building [LinkMessage].
/// The [LinkMessageBuilder] is designed for advanced user, wrapper
/// structs/functions are created
#[must_use]
pub struct LinkMessageBuilder<T> {
    pub(crate) header: LinkHeader,
    pub(crate) info_kind: Option<InfoKind>,
    pub(crate) info_data: Option<InfoData>,
    pub(crate) port_kind: Option<InfoPortKind>,
    pub(crate) port_data: Option<InfoPortData>,
    pub(crate) extra_attriutes: Vec<LinkAttribute>,
    pre_build_info_data_process_fn: Option<fn(&T, &mut Option<InfoData>)>,
    pub(crate) iface_self: T,
}

impl<T: Default> Default for LinkMessageBuilder<T> {
    fn default() -> Self {
        Self {
            header: Default::default(),
            info_kind: None,
            info_data: Default::default(),
            extra_attriutes: Default::default(),
            port_kind: None,
            port_data: None,
            pre_build_info_data_process_fn: None,
            iface_self: T::default(),
        }
    }
}

impl<T: Default> LinkMessageBuilder<T> {
    pub fn new_with_info_kind(info_kind: InfoKind) -> Self {
        Self {
            info_kind: Some(info_kind),
            ..Default::default()
        }
    }
}

impl<T> LinkMessageBuilder<T> {
    pub(crate) fn set_pre_build_info_data_func(
        &mut self,
        f: fn(&T, &mut Option<InfoData>),
    ) {
        self.pre_build_info_data_process_fn = Some(f);
    }

    /// Set arbitrary [LinkHeader]
    pub fn set_header(self, header: LinkHeader) -> Self {
        let mut ret = self;
        ret.header = header;
        ret
    }

    /// Append arbitrary [LinkAttribute]
    pub fn append_attribute(self, link_attr: LinkAttribute) -> Self {
        let mut ret = self;
        ret.extra_attriutes.push(link_attr);
        ret
    }

    /// Set arbitrary [InfoData]
    pub fn set_info_data(self, info_data: InfoData) -> Self {
        let mut ret = self;
        ret.info_data = Some(info_data);
        ret
    }

    /// Set the link up (equivalent to `ip link set dev DEV up`)
    pub fn up(self) -> Self {
        let mut ret = self;
        ret.header.flags |= LinkFlags::Up;
        ret.header.change_mask |= LinkFlags::Up;
        ret
    }

    /// Set the link down (equivalent to `ip link set dev DEV down`)
    pub fn down(self) -> Self {
        let mut ret = self;
        ret.header.flags.remove(LinkFlags::Up);
        ret.header.change_mask |= LinkFlags::Up;
        ret
    }

    /// Enable or disable promiscious mode of the link with the given index
    /// (equivalent to `ip link set dev DEV promisc on/off`)
    pub fn promiscuous(self, enable: bool) -> Self {
        let mut ret = self;
        if enable {
            ret.header.flags |= LinkFlags::Promisc;
        } else {
            ret.header.flags.remove(LinkFlags::Promisc);
        }
        ret.header.change_mask |= LinkFlags::Promisc;
        ret
    }

    /// Enable or disable the ARP protocol of the link with the given index
    /// (equivalent to `ip link set dev DEV arp on/off`)
    pub fn arp(self, enable: bool) -> Self {
        let mut ret = self;
        if enable {
            ret.header.flags.remove(LinkFlags::NoArp);
        } else {
            ret.header.flags |= LinkFlags::NoArp;
        }
        ret.header.change_mask |= LinkFlags::NoArp;
        ret
    }

    /// Enable or disable multicast on the link (equivalent to
    /// `ip link set DEV multicast on/off`)
    pub fn multicast(self, enable: bool) -> Self {
        let mut ret = self;
        if enable {
            ret.header.flags |= LinkFlags::Multicast;
        } else {
            ret.header.flags.remove(LinkFlags::Multicast);
        }
        ret.header.change_mask |= LinkFlags::Multicast;
        ret
    }

    /// Enable or disable allmulticast mode on the link (equivalent to
    /// `ip link set DEV allmulticast on/off`)
    pub fn allmulticast(self, enable: bool) -> Self {
        let mut ret = self;
        if enable {
            ret.header.flags |= LinkFlags::AllMulti;
        } else {
            ret.header.flags.remove(LinkFlags::AllMulti);
        }
        ret.header.change_mask |= LinkFlags::AllMulti;
        ret
    }

    /// Enable or disable dynamic flag on the link (equivalent to
    /// `ip link set DEV dynamic on/off`)
    pub fn dynamic(self, enable: bool) -> Self {
        let mut ret = self;
        if enable {
            ret.header.flags |= LinkFlags::Dynamic;
        } else {
            ret.header.flags.remove(LinkFlags::Dynamic);
        }
        ret.header.change_mask |= LinkFlags::Dynamic;
        ret
    }

    /// Enable or disable notrailers flag on the link (equivalent to
    /// `ip link set DEV trailers on/off`)
    pub fn notrailers(self, enable: bool) -> Self {
        let mut ret = self;
        if enable {
            ret.header.flags.remove(LinkFlags::NoTrailers);
        } else {
            ret.header.flags |= LinkFlags::NoTrailers;
        }
        ret.header.change_mask |= LinkFlags::NoTrailers;
        ret
    }

    pub fn name(self, name: impl Into<String>) -> Self {
        self.append_attribute(LinkAttribute::IfName(name.into()))
    }

    /// Set the mtu of the link with the given index (equivalent to
    /// `ip link set DEV mtu MTU`)
    pub fn mtu(self, mtu: u32) -> Self {
        self.append_attribute(LinkAttribute::Mtu(mtu))
    }

    /// Interface index, used for querying, modifying, or deleting an existing
    /// interface.
    pub fn ifindex(self, ifindex: u32) -> Self {
        let mut ret = self;
        ret.header.index = ifindex;
        ret
    }

    pub fn interface_family(self, family: AddressFamily) -> Self {
        let mut ret = self;
        ret.header.interface_family = family;
        ret
    }

    /// Define the hardware address of the link when creating it (equivalent to
    /// `ip link add NAME address ADDRESS`)
    pub fn address(self, address: Vec<u8>) -> Self {
        self.append_attribute(LinkAttribute::Address(address))
    }

    /// Move this network device into the network namespace of the process with
    /// the given `pid`.
    pub fn setns_by_pid(self, pid: u32) -> Self {
        self.append_attribute(LinkAttribute::NetNsPid(pid))
    }

    /// Move this network device into the network namespace corresponding to the
    /// given file descriptor.
    pub fn setns_by_fd(self, fd: RawFd) -> Self {
        self.append_attribute(LinkAttribute::NetNsFd(fd))
    }

    /// The physical device to act operate on. (e.g. the parent interface of
    /// VLAN/VxLAN)
    pub fn link(self, ifindex: u32) -> Self {
        self.append_attribute(LinkAttribute::Link(ifindex))
    }

    /// Define controller interface index (similar to
    /// ip link set NAME master CONTROLLER_NAME)
    pub fn controller(self, ctrl_index: u32) -> Self {
        self.append_attribute(LinkAttribute::Controller(ctrl_index))
    }

    /// Detach the link from its _controller_. This is equivalent to `ip link
    /// set LINK nomaster`. To succeed, the link that is being detached must be
    /// UP.
    pub fn nocontroller(self) -> Self {
        self.append_attribute(LinkAttribute::Controller(0))
    }

    /// Set the tx queue length (equivalent to `ip link set DEV txqueuelen
    /// QLEN`)
    pub fn txqueuelen(self, len: u32) -> Self {
        self.append_attribute(LinkAttribute::TxQueueLen(len))
    }

    /// Set the broadcast address (equivalent to `ip link set DEV broadcast
    /// LLADDR`)
    pub fn broadcast(self, addr: Vec<u8>) -> Self {
        self.append_attribute(LinkAttribute::Broadcast(addr))
    }

    /// Set the device group (equivalent to `ip link set DEV group GROUP`)
    pub fn link_group(self, group: u32) -> Self {
        self.append_attribute(LinkAttribute::Group(group))
    }

    /// Set protodown state (equivalent to `ip link set DEV protodown on/off`)
    pub fn protodown(self, on: bool) -> Self {
        self.append_attribute(LinkAttribute::ProtoDown(on))
    }

    /// Set carrier state (equivalent to `ip link set DEV carrier on/off`)
    pub fn carrier(self, on: bool) -> Self {
        self.append_attribute(LinkAttribute::Carrier(on))
    }

    /// Set the operational state (equivalent to `ip link set DEV state STATE`)
    pub fn operstate(self, state: State) -> Self {
        self.append_attribute(LinkAttribute::OperState(state))
    }

    /// Set the interface alias (equivalent to `ip link set DEV alias NAME`)
    pub fn alias(self, name: impl Into<String>) -> Self {
        self.append_attribute(LinkAttribute::IfAlias(name.into()))
    }

    pub fn set_port_kind(self, port_kind: InfoPortKind) -> Self {
        let mut ret = self;
        ret.port_kind = Some(port_kind);
        ret
    }

    /// Include port settings.
    /// The [`LinkBondPort`](crate::LinkBondPort) and
    /// [`LinkBridgePort`](crate::LinkBridgePort) are the helpers
    pub fn set_port_data(self, port_data: InfoPortData) -> Self {
        let mut ret = self;
        ret.port_data = Some(port_data);
        ret
    }

    /// Set the alternative names of the link.
    ///
    /// This is used by `RTM_NEWLINKPROP` and `RTM_DELLINKPROP`, equivalent to
    /// `ip link property add altname ALT_IFNAME dev LINK` and
    /// `ip link property del altname ALT_IFNAME dev LINK`. Both owned and
    /// borrowed strings are accepted, including a borrowed iterator of
    /// strings.
    pub fn alt_ifname(
        self,
        alt_ifnames: impl IntoIterator<Item = impl AsRef<str>>,
    ) -> Self {
        let props = alt_ifnames
            .into_iter()
            .map(|alt_ifname| Prop::AltIfName(alt_ifname.as_ref().to_string()))
            .collect();
        self.append_attribute(LinkAttribute::PropList(props))
    }

    pub fn build(self) -> LinkMessage {
        let mut message = LinkMessage::default();
        message.header = self.header;

        if !self.extra_attriutes.is_empty() {
            message.attributes = self.extra_attriutes;
        }

        let mut link_infos: Vec<LinkInfo> = Vec::new();
        if let Some(info_kind) = self.info_kind {
            link_infos.push(LinkInfo::Kind(info_kind));
        }

        let mut info_data = self.info_data;
        if let Some(pre_build_fn) = self.pre_build_info_data_process_fn {
            pre_build_fn(&self.iface_self, &mut info_data);
        }
        if let Some(info_data) = info_data {
            link_infos.push(LinkInfo::Data(info_data));
        }

        if let Some(port_kind) = self.port_kind {
            link_infos.push(LinkInfo::PortKind(port_kind));
        }

        if let Some(port_data) = self.port_data {
            link_infos.push(LinkInfo::PortData(port_data));
        }

        if !link_infos.is_empty() {
            message.attributes.push(LinkAttribute::LinkInfo(link_infos));
        }

        message
    }
}

impl LinkMessageBuilder<LinkUnspec> {
    pub fn new() -> Self {
        Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn operstate_accepts_typed_state() {
        let message =
            LinkUnspec::new_with_ifindex(7).operstate(State::Up).build();

        assert_eq!(
            message.attributes,
            vec![LinkAttribute::OperState(State::Up)]
        );
    }

    #[test]
    fn alt_ifname_accepts_borrowed_strings() {
        let alt_ifnames = vec!["alt0", "alt1"];

        let message = LinkUnspec::new_with_ifindex(7)
            .alt_ifname(&alt_ifnames)
            .build();

        assert_eq!(message.header.index, 7);
        assert_eq!(
            message.attributes,
            vec![LinkAttribute::PropList(vec![
                Prop::AltIfName("alt0".to_string()),
                Prop::AltIfName("alt1".to_string()),
            ])]
        );
    }
}
