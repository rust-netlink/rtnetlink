// SPDX-License-Identifier: MIT

use netlink_packet_route::{
    tc::{
        TcAction, TcActionAttribute, TcActionGeneric, TcActionMirror,
        TcActionMirrorOption, TcActionOption, TcActionType, TcAttribute,
        TcFilterU32, TcFilterU32Option, TcHandle, TcMessage, TcMirror,
        TcMirrorActionType, TcOption, TcU32Key, TcU32Selector,
        TcU32SelectorFlags,
    },
    AddressFamily,
};

use super::target::{set_chain, set_parent, TcTarget};

/// Helper struct for building [TcMessage].
#[derive(Debug, Clone, Default)]
#[must_use]
pub struct TcMessageBuilder {
    message: TcMessage,
}

impl TcMessageBuilder {
    /// Create a new [TcMessageBuilder].
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a new [TcMessageBuilder] with the given target.
    pub fn with_target(target: TcTarget) -> Self {
        Self::new().target(target)
    }

    /// Create a new [TcMessageBuilder] targeting the given interface index.
    pub fn with_dev(ifindex: u32) -> Self {
        Self::new().dev(ifindex)
    }

    /// Set the target of the message.
    pub fn target(mut self, target: TcTarget) -> Self {
        target.apply(&mut self.message);
        self
    }

    /// Set the target to a network device.
    pub fn dev(self, ifindex: u32) -> Self {
        self.target(TcTarget::Dev(ifindex))
    }

    /// Set the target to a shared filter block.
    ///
    /// This is only valid for filters and chains.
    pub fn block(self, block: u32) -> Self {
        self.target(TcTarget::Block(block))
    }

    /// Sets the address family.
    pub fn family(mut self, family: AddressFamily) -> Self {
        self.message.header.family = family;
        self
    }

    /// Sets the qdisc handle.
    pub fn handle(mut self, major: u16, minor: u16) -> Self {
        self.message.header.handle = TcHandle::new(major, minor);
        self
    }

    /// Sets the parent.
    pub fn parent(mut self, parent: u32) -> Self {
        set_parent(&mut self.message, parent.into());
        self
    }

    /// Sets the parent to root.
    pub fn root(mut self) -> Self {
        set_parent(&mut self.message, TcHandle::ROOT);
        self
    }

    /// Sets the parent to the ingress filter parent.
    pub fn parent_ingress(mut self) -> Self {
        set_parent(
            &mut self.message,
            TcHandle::new(0xffff, TcHandle::MIN_INGRESS),
        );
        self
    }

    /// Sets the parent to the egress filter parent.
    pub fn parent_egress(mut self) -> Self {
        set_parent(
            &mut self.message,
            TcHandle::new(0xffff, TcHandle::MIN_EGRESS),
        );
        self
    }

    /// Create an ingress qdisc.
    pub fn ingress_qdisc(mut self) -> Self {
        set_parent(&mut self.message, TcHandle::INGRESS);
        self.message.header.handle = TcHandle::from(0xffff0000);
        self.message
            .attributes
            .push(TcAttribute::Kind("ingress".to_string()));
        self
    }

    /// Sets the chain index.
    pub fn chain(mut self, chain: u32) -> Self {
        set_chain(&mut self.message, chain);
        self
    }

    /// Sets the priority.
    ///
    /// Equivalent to `priority PRIO` or `pref PRIO`.
    pub fn priority(mut self, priority: u16) -> Self {
        self.message.header.info =
            (u32::from(priority) << 16) | (self.message.header.info & 0xffff);
        self
    }

    /// Sets the protocol.
    ///
    /// Equivalent to `protocol PROT`. The protocol is converted to network
    /// byte order.
    pub fn protocol(mut self, protocol: u16) -> Self {
        self.message.header.info = (self.message.header.info & 0xffff_0000)
            | u32::from(protocol.to_be());
        self
    }

    /// Use the 32-bit filter to match arbitrary bitfields in the packet.
    ///
    /// Equivalent to `tc filter ... u32`. Any previously configured filter
    /// kind and options are replaced.
    pub fn u32(mut self, options: &[TcFilterU32Option]) -> Self {
        self.message.attributes.retain(|nla| {
            !matches!(nla, TcAttribute::Kind(_) | TcAttribute::Options(_))
        });
        self.message
            .attributes
            .push(TcAttribute::Kind(TcFilterU32::KIND.to_string()));
        let nla_opts = options.iter().cloned().map(TcOption::U32).collect();
        self.message.attributes.push(TcAttribute::Options(nla_opts));
        self
    }

    /// Use the 32-bit filter to redirect traffic.
    ///
    /// Equivalent to
    /// `tc filter add [dev source] [parent ffff:] [protocol all] \
    ///     u32 match u8 0 0 action mirred egress redirect dev dest`.
    ///
    /// The caller must set a compatible parent. Any previously configured
    /// filter kind and options are replaced.
    pub fn redirect(self, dst_ifindex: u32) -> Self {
        let mut selector = TcU32Selector::default();
        selector.flags = TcU32SelectorFlags::Terminal;
        selector.nkeys = 1;
        selector.keys = vec![TcU32Key::default()];
        let mut mirror = TcMirror::default();
        mirror.generic = TcActionGeneric::default();
        mirror.generic.action = TcActionType::Stolen;
        mirror.eaction = TcMirrorActionType::EgressRedir;
        mirror.ifindex = dst_ifindex;
        let mut action = TcAction::default();
        action.attributes = vec![
            TcActionAttribute::Kind(TcActionMirror::KIND.to_string()),
            TcActionAttribute::Options(vec![TcActionOption::Mirror(
                TcActionMirrorOption::Parms(mirror),
            )]),
        ];
        let options = vec![
            TcFilterU32Option::Selector(selector),
            TcFilterU32Option::Action(vec![action]),
        ];
        self.u32(&options)
    }

    /// Return a mutable reference to the message being built.
    pub fn get_mut(&mut self) -> &mut TcMessage {
        &mut self.message
    }

    /// Append an arbitrary [TcAttribute].
    pub fn append_attribute(mut self, attribute: TcAttribute) -> Self {
        self.message.attributes.push(attribute);
        self
    }

    /// Builds [TcMessage].
    pub fn build(self) -> TcMessage {
        self.message
    }
}

#[cfg(test)]
mod tests {
    use netlink_packet_route::tc::{TcHandle, TcHeader};

    use super::*;

    #[test]
    fn dev_target_sets_interface_index() {
        let message = TcMessageBuilder::with_target(TcTarget::Dev(3)).build();
        assert_eq!(message.header.index, 3);
        assert_eq!(message.header.parent, TcHandle::UNSPEC);
    }

    #[test]
    fn block_target_sets_magic_index_and_parent() {
        let message = TcMessageBuilder::with_target(TcTarget::Block(7)).build();
        assert_eq!(
            message.header.index,
            TcHeader::TCM_IFINDEX_MAGIC_BLOCK as i32
        );
        assert_eq!(message.header.parent, 7.into());
    }

    #[test]
    fn parent_cancels_block_target() {
        let message = TcMessageBuilder::with_target(TcTarget::Block(7))
            .parent(0x10000)
            .build();
        assert_eq!(message.header.index, 0);
        assert_eq!(message.header.parent, 0x10000.into());
    }

    #[test]
    fn dev_cancels_block_target() {
        let message = TcMessageBuilder::with_target(TcTarget::Block(7))
            .dev(3)
            .build();
        assert_eq!(message.header.index, 3);
        assert_eq!(message.header.parent, TcHandle::UNSPEC);
    }

    #[test]
    fn chain_replaces_existing_chain() {
        let message = TcMessageBuilder::new().chain(1).chain(2).build();
        let chains: Vec<_> = message
            .attributes
            .iter()
            .filter_map(|attribute| match attribute {
                TcAttribute::Chain(chain) => Some(*chain),
                _ => None,
            })
            .collect();
        assert_eq!(chains, vec![2]);
    }

    #[test]
    fn parent_ingress_keeps_dev_target() {
        let message = TcMessageBuilder::with_dev(3).parent_ingress().build();
        assert_eq!(message.header.index, 3);
        assert_eq!(
            message.header.parent,
            TcHandle::new(0xffff, TcHandle::MIN_INGRESS)
        );
    }

    #[test]
    fn priority_and_protocol_share_info() {
        let message = TcMessageBuilder::new()
            .priority(0x1234)
            .protocol(0x0800)
            .build();
        assert_eq!(message.header.info, 0x1234_0008);
    }

    #[test]
    fn ingress_qdisc_sets_parent_handle_and_kind() {
        let message = TcMessageBuilder::new().ingress_qdisc().build();
        assert_eq!(message.header.parent, TcHandle::INGRESS);
        assert_eq!(message.header.handle, 0xffff0000.into());
        assert!(message.attributes.iter().any(|attribute| {
            matches!(
                attribute,
                TcAttribute::Kind(kind) if kind == "ingress"
            )
        }));
    }

    #[test]
    fn redirect_adds_u32_filter_once() {
        let message = TcMessageBuilder::new().redirect(7).build();
        assert!(message
            .attributes
            .iter()
            .any(|attribute| matches!(attribute, TcAttribute::Kind(_))));
        assert!(message
            .attributes
            .iter()
            .any(|attribute| matches!(attribute, TcAttribute::Options(_))));
    }

    #[test]
    fn redirect_replaces_previous_u32_filter() {
        let message = TcMessageBuilder::new().redirect(7).redirect(8).build();
        let kind_count = message
            .attributes
            .iter()
            .filter(|attribute| matches!(attribute, TcAttribute::Kind(_)))
            .count();
        let options_count = message
            .attributes
            .iter()
            .filter(|attribute| matches!(attribute, TcAttribute::Options(_)))
            .count();
        assert_eq!(kind_count, 1);
        assert_eq!(options_count, 1);
    }
}
