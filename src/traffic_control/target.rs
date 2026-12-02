// SPDX-License-Identifier: MIT

use netlink_packet_route::tc::{TcAttribute, TcHandle, TcHeader, TcMessage};

/// Target of a traffic-control request.
///
/// The target is applied to the request message. For dump requests, a
/// request without a target dumps all matching objects, which is the
/// equivalent of running `tc ... show` without `dev`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TcTarget {
    /// Target a network device by interface index.
    Dev(u32),
    /// Target a shared filter block by block index.
    ///
    /// This is only valid for filter and chain requests. It sets
    /// `tcm_ifindex` to `TCM_IFINDEX_MAGIC_BLOCK` and `tcm_parent` to the
    /// block index, matching the kernel's `tcm_block_index` alias.
    Block(u32),
}

impl TcTarget {
    pub(crate) fn apply(self, message: &mut TcMessage) {
        match self {
            Self::Dev(index) => set_dev(message, index),
            Self::Block(block) => set_block(message, block),
        }
    }
}

pub(crate) fn set_dev(message: &mut TcMessage, ifindex: u32) {
    debug_assert!(
        ifindex <= i32::MAX as u32,
        "interface index does not fit in the kernel's i32 field"
    );
    // A block target stores its index in `tcm_parent`. Clear it when
    // switching back to a device target unless the caller explicitly sets a
    // new parent afterwards.
    if message.header.index == TcHeader::TCM_IFINDEX_MAGIC_BLOCK as i32 {
        message.header.parent = TcHandle::UNSPEC;
    }
    message.header.index = ifindex as i32;
}

pub(crate) fn set_block(message: &mut TcMessage, block: u32) {
    message.header.index = TcHeader::TCM_IFINDEX_MAGIC_BLOCK as i32;
    message.header.parent = block.into();
}

pub(crate) fn set_parent(message: &mut TcMessage, parent: TcHandle) {
    // `tcm_block_index` is an alias of `tcm_parent`. Setting a parent
    // therefore cancels a previous block target and falls back to an
    // all-device dump if no device was selected.
    if message.header.index == TcHeader::TCM_IFINDEX_MAGIC_BLOCK as i32 {
        message.header.index = 0;
    }
    message.header.parent = parent;
}

pub(crate) fn set_chain(message: &mut TcMessage, chain: u32) {
    message
        .attributes
        .retain(|attribute| !matches!(attribute, TcAttribute::Chain(_)));
    message.attributes.push(TcAttribute::Chain(chain));
}
