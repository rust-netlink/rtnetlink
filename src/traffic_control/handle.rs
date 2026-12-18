// SPDX-License-Identifier: MIT

use netlink_packet_core::{NLM_F_CREATE, NLM_F_EXCL, NLM_F_REPLACE};
use netlink_packet_route::tc::TcMessage;

use super::{
    QDiscDelRequest, QDiscDumpRequest, QDiscNewRequest, TcMessageBuilder,
    TcTarget, TrafficChainDumpRequest, TrafficClassDumpRequest,
    TrafficFilterDelRequest, TrafficFilterDumpRequest, TrafficFilterNewRequest,
};
use crate::Handle;

#[derive(Debug, Clone)]
pub struct QDiscHandle(Handle);

impl QDiscHandle {
    pub fn new(handle: Handle) -> Self {
        QDiscHandle(handle)
    }

    /// Retrieve the list of qdisc (equivalent to `tc qdisc show`).
    ///
    /// Without a target the request dumps all interfaces. Use
    /// [`QDiscDumpRequest::dev()`] to restrict the dump to one interface.
    pub fn dump(&self) -> QDiscDumpRequest {
        QDiscDumpRequest::new(self.0.clone())
    }

    /// Create a new qdisc, don't replace if the object already exists.
    /// (equivalent to `tc qdisc add dev STRING`)
    ///
    /// The target is taken from `message`. Use [`QDiscHandle::add_ifindex()`]
    /// to build a message for one interface.
    ///
    /// The [TcMessage] can be built with [TcMessageBuilder].
    pub fn add(&self, message: TcMessage) -> QDiscNewRequest {
        QDiscNewRequest::new(self.0.clone(), message, NLM_F_EXCL | NLM_F_CREATE)
    }

    /// Create a new qdisc on the given interface index, don't replace if the
    /// object already exists.
    /// (equivalent to `tc qdisc add dev STRING`)
    pub fn add_ifindex(&self, ifindex: u32) -> QDiscNewRequest {
        self.add(TcMessageBuilder::with_dev(ifindex).build())
    }

    /// Change the qdisc, the handle cannot be changed and neither can the
    /// parent. In other words, change cannot move a node.
    /// (equivalent to `tc qdisc change dev STRING`)
    ///
    /// The target is taken from `message`.
    ///
    /// The [TcMessage] can be built with [TcMessageBuilder].
    pub fn change(&self, message: TcMessage) -> QDiscNewRequest {
        QDiscNewRequest::new(self.0.clone(), message, 0)
    }

    /// Change the qdisc on the given interface index.
    /// (equivalent to `tc qdisc change dev STRING`)
    pub fn change_ifindex(&self, ifindex: u32) -> QDiscNewRequest {
        self.change(TcMessageBuilder::with_dev(ifindex).build())
    }

    /// Replace existing matching qdisc, create qdisc if it doesn't already
    /// exist. (equivalent to `tc qdisc replace dev STRING`)
    ///
    /// The target is taken from `message`.
    ///
    /// The [TcMessage] can be built with [TcMessageBuilder].
    pub fn replace(&self, message: TcMessage) -> QDiscNewRequest {
        QDiscNewRequest::new(
            self.0.clone(),
            message,
            NLM_F_CREATE | NLM_F_REPLACE,
        )
    }

    /// Replace existing matching qdisc on the given interface index, create
    /// qdisc if it doesn't already exist.
    /// (equivalent to `tc qdisc replace dev STRING`)
    pub fn replace_ifindex(&self, ifindex: u32) -> QDiscNewRequest {
        self.replace(TcMessageBuilder::with_dev(ifindex).build())
    }

    /// Performs a replace where the node must exist already.
    /// (equivalent to `tc qdisc link dev STRING`)
    ///
    /// The target is taken from `message`.
    ///
    /// The [TcMessage] can be built with [TcMessageBuilder].
    pub fn link(&self, message: TcMessage) -> QDiscNewRequest {
        QDiscNewRequest::new(self.0.clone(), message, NLM_F_REPLACE)
    }

    /// Performs a replace where the node must exist already, on the given
    /// interface index. (equivalent to `tc qdisc link dev STRING`)
    pub fn link_ifindex(&self, ifindex: u32) -> QDiscNewRequest {
        self.link(TcMessageBuilder::with_dev(ifindex).build())
    }

    /// Delete the qdisc (equivalent to `tc qdisc del dev STRING`).
    ///
    /// The target is taken from `message`.
    ///
    /// The [TcMessage] can be built with [TcMessageBuilder].
    pub fn del(&self, message: TcMessage) -> QDiscDelRequest {
        QDiscDelRequest::new(self.0.clone(), message)
    }

    /// Delete the qdisc on the given interface index.
    /// (equivalent to `tc qdisc del dev STRING`)
    pub fn del_ifindex(&self, ifindex: u32) -> QDiscDelRequest {
        self.del(TcMessageBuilder::with_dev(ifindex).build())
    }
}

#[derive(Debug, Clone)]
pub struct TrafficClassHandle(Handle);

impl TrafficClassHandle {
    pub fn new(handle: Handle) -> Self {
        TrafficClassHandle(handle)
    }

    /// Retrieve the list of traffic class (equivalent to
    /// `tc class show dev <interface_name>`).
    ///
    /// Without a target the request dumps all interfaces. Use
    /// [`TrafficClassDumpRequest::dev()`] to restrict the dump to one
    /// interface.
    pub fn dump(&self) -> TrafficClassDumpRequest {
        TrafficClassDumpRequest::new(self.0.clone())
    }
}

#[derive(Debug, Clone)]
pub struct TrafficFilterHandle(Handle);

impl TrafficFilterHandle {
    pub fn new(handle: Handle) -> Self {
        TrafficFilterHandle(handle)
    }

    /// Retrieve the list of filter (equivalent to
    /// `tc filter show dev <iface_name>`).
    ///
    /// Without a target the request dumps all interfaces. Use
    /// [`TrafficFilterDumpRequest::dev()`] or
    /// [`TrafficFilterDumpRequest::block()`] to select a target.
    pub fn dump(&self) -> TrafficFilterDumpRequest {
        TrafficFilterDumpRequest::new(self.0.clone())
    }

    /// Add a filter to a node, don't replace if the object already exists.
    /// (equivalent to `tc filter add dev STRING`)
    ///
    /// The target is taken from `message`. Use
    /// [`TrafficFilterHandle::add_ifindex()`] or
    /// [`TrafficFilterHandle::add_block()`] to build a message for one
    /// target.
    ///
    /// The [TcMessage] can be built with [TcMessageBuilder].
    pub fn add(&self, message: TcMessage) -> TrafficFilterNewRequest {
        TrafficFilterNewRequest::new(
            self.0.clone(),
            message,
            NLM_F_EXCL | NLM_F_CREATE,
        )
    }

    /// Add a filter to the given interface index, don't replace if the
    /// object already exists. (equivalent to `tc filter add dev STRING`)
    pub fn add_ifindex(&self, ifindex: u32) -> TrafficFilterNewRequest {
        self.add(TcMessageBuilder::with_dev(ifindex).build())
    }

    /// Add a filter to the given block index, don't replace if the object
    /// already exists. (equivalent to `tc filter add block BLOCK_INDEX`)
    pub fn add_block(&self, block: u32) -> TrafficFilterNewRequest {
        self.add(TcMessageBuilder::with_target(TcTarget::Block(block)).build())
    }

    /// Delete a filter (equivalent to `tc filter del dev STRING`).
    ///
    /// The target is taken from `message`.
    ///
    /// The [TcMessage] can be built with [TcMessageBuilder].
    pub fn del(&self, message: TcMessage) -> TrafficFilterDelRequest {
        TrafficFilterDelRequest::new(self.0.clone(), message)
    }

    /// Delete a filter on the given interface index.
    /// (equivalent to `tc filter del dev STRING`)
    pub fn del_ifindex(&self, ifindex: u32) -> TrafficFilterDelRequest {
        self.del(TcMessageBuilder::with_dev(ifindex).build())
    }

    /// Delete a filter on the given block index.
    /// (equivalent to `tc filter del block BLOCK_INDEX`)
    pub fn del_block(&self, block: u32) -> TrafficFilterDelRequest {
        self.del(TcMessageBuilder::with_target(TcTarget::Block(block)).build())
    }

    /// Change the filter, the handle cannot be changed and neither can the
    /// parent. In other words, change cannot move a node.
    /// (equivalent to `tc filter change dev STRING`)
    ///
    /// The target is taken from `message`.
    ///
    /// The [TcMessage] can be built with [TcMessageBuilder].
    pub fn change(&self, message: TcMessage) -> TrafficFilterNewRequest {
        TrafficFilterNewRequest::new(self.0.clone(), message, 0)
    }

    /// Change the filter on the given interface index.
    /// (equivalent to `tc filter change dev STRING`)
    pub fn change_ifindex(&self, ifindex: u32) -> TrafficFilterNewRequest {
        self.change(TcMessageBuilder::with_dev(ifindex).build())
    }

    /// Change the filter on the given block index.
    /// (equivalent to `tc filter change block BLOCK_INDEX`)
    pub fn change_block(&self, block: u32) -> TrafficFilterNewRequest {
        self.change(
            TcMessageBuilder::with_target(TcTarget::Block(block)).build(),
        )
    }

    /// Replace existing matching filter, create filter if it doesn't already
    /// exist. (equivalent to `tc filter replace dev STRING`)
    ///
    /// The target is taken from `message`.
    ///
    /// The [TcMessage] can be built with [TcMessageBuilder].
    pub fn replace(&self, message: TcMessage) -> TrafficFilterNewRequest {
        TrafficFilterNewRequest::new(self.0.clone(), message, NLM_F_CREATE)
    }

    /// Replace existing matching filter on the given interface index, create
    /// filter if it doesn't already exist.
    /// (equivalent to `tc filter replace dev STRING`)
    pub fn replace_ifindex(&self, ifindex: u32) -> TrafficFilterNewRequest {
        self.replace(TcMessageBuilder::with_dev(ifindex).build())
    }

    /// Replace existing matching filter on the given block index, create
    /// filter if it doesn't already exist.
    /// (equivalent to `tc filter replace block BLOCK_INDEX`)
    pub fn replace_block(&self, block: u32) -> TrafficFilterNewRequest {
        self.replace(
            TcMessageBuilder::with_target(TcTarget::Block(block)).build(),
        )
    }
}

#[derive(Debug, Clone)]
pub struct TrafficChainHandle(Handle);

impl TrafficChainHandle {
    pub fn new(handle: Handle) -> Self {
        TrafficChainHandle(handle)
    }

    /// Retrieve the list of chain (equivalent to
    /// `tc chain show dev <iface_name>`).
    ///
    /// Without a target the request dumps all interfaces. Use
    /// [`TrafficChainDumpRequest::dev()`] or
    /// [`TrafficChainDumpRequest::block()`] to select a target.
    pub fn dump(&self) -> TrafficChainDumpRequest {
        TrafficChainDumpRequest::new(self.0.clone())
    }
}
