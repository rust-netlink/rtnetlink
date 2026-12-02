// SPDX-License-Identifier: MIT

use futures_util::stream::StreamExt;
use netlink_packet_core::{NetlinkMessage, NLM_F_ACK, NLM_F_REQUEST};
use netlink_packet_route::{
    tc::{TcHandle, TcMessage},
    RouteNetlinkMessage,
};

use super::target::{set_chain, set_parent, TcTarget};
use crate::{try_nl, Error, Handle};

#[derive(Debug, Clone)]
pub struct TrafficFilterDelRequest {
    handle: Handle,
    message: TcMessage,
    flags: u16,
}

impl TrafficFilterDelRequest {
    pub(crate) fn new(handle: Handle, message: TcMessage) -> Self {
        Self {
            handle,
            message,
            flags: NLM_F_REQUEST | NLM_F_ACK,
        }
    }

    /// Return a mutable reference to the request message.
    pub fn message_mut(&mut self) -> &mut TcMessage {
        &mut self.message
    }

    /// Execute the request
    pub async fn execute(self) -> Result<(), Error> {
        let Self {
            mut handle,
            message,
            flags,
        } = self;

        let mut req = NetlinkMessage::from(
            RouteNetlinkMessage::DelTrafficFilter(message),
        );
        req.header.flags = flags;

        let mut response = handle.request(req)?;
        if let Some(message) = response.next().await {
            try_nl!(message);
        }

        Ok(())
    }

    /// Set the target of the request.
    pub fn target(mut self, target: TcTarget) -> Self {
        target.apply(&mut self.message);
        self
    }

    /// Restrict the request to the given interface index.
    /// Equivalent to `dev STRING`, dev and block are mutually exclusive.
    pub fn dev(self, index: u32) -> Self {
        self.target(TcTarget::Dev(index))
    }

    /// Restrict the request to the given block index.
    /// Equivalent to `block BLOCK_INDEX`.
    pub fn block(self, block_index: u32) -> Self {
        self.target(TcTarget::Block(block_index))
    }

    /// Set parent.
    /// Equivalent to `[ root | ingress | egress | parent CLASSID ]`.
    ///
    /// Setting a parent cancels a previous block target.
    pub fn parent(mut self, parent: u32) -> Self {
        set_parent(&mut self.message, parent.into());
        self
    }

    /// Set parent to root.
    pub fn root(mut self) -> Self {
        set_parent(&mut self.message, TcHandle::ROOT);
        self
    }

    /// Set parent to the ingress filter parent.
    pub fn parent_ingress(mut self) -> Self {
        set_parent(
            &mut self.message,
            TcHandle::new(0xffff, TcHandle::MIN_INGRESS),
        );
        self
    }

    /// Set parent to the egress filter parent.
    pub fn parent_egress(mut self) -> Self {
        set_parent(
            &mut self.message,
            TcHandle::new(0xffff, TcHandle::MIN_EGRESS),
        );
        self
    }

    /// Set the chain index.
    pub fn chain(mut self, chain: u32) -> Self {
        set_chain(&mut self.message, chain);
        self
    }
}
