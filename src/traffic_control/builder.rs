// SPDX-License-Identifier: MIT

use netlink_packet_route::{
    tc::{TcAttribute, TcHandle, TcMessage},
    AddressFamily,
};

use super::target::{set_chain, set_parent, TcTarget};

/// Helper struct for building [TcMessage].
#[derive(Debug, Clone, Default)]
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
    pub fn with_dev(index: u32) -> Self {
        Self::new().dev(index)
    }

    /// Set the target of the message.
    pub fn target(mut self, target: TcTarget) -> Self {
        target.apply(&mut self.message);
        self
    }

    /// Set the target to a network device.
    pub fn dev(self, index: u32) -> Self {
        self.target(TcTarget::Dev(index))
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

    /// Sets the chain index.
    pub fn chain(mut self, chain: u32) -> Self {
        set_chain(&mut self.message, chain);
        self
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
}
