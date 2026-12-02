// SPDX-License-Identifier: MIT

use futures_util::stream::StreamExt;
use netlink_packet_core::{NetlinkMessage, NLM_F_ACK, NLM_F_REQUEST};
use netlink_packet_route::{link::LinkMessage, RouteNetlinkMessage};

use crate::{try_nl, Error, Handle};

/// A request that sends `RTM_SETLINK`.
///
/// This is not the netlink message used by `ip link set`; see
/// [`crate::LinkHandle::set()`] for the distinction and
/// [`crate::LinkHandle::change()`] for the canonical `ip link set`
/// equivalent.
#[derive(Debug, Clone)]
#[must_use]
pub struct LinkSetRequest {
    handle: Handle,
    message: LinkMessage,
}

impl LinkSetRequest {
    pub(crate) fn new(handle: Handle, message: LinkMessage) -> Self {
        LinkSetRequest { handle, message }
    }

    /// Return a mutable reference to the request message.
    pub fn message_mut(&mut self) -> &mut LinkMessage {
        &mut self.message
    }

    /// Execute the request
    pub async fn execute(self) -> Result<(), Error> {
        let LinkSetRequest {
            mut handle,
            message,
        } = self;
        let mut req =
            NetlinkMessage::from(RouteNetlinkMessage::SetLink(message));
        req.header.flags = NLM_F_REQUEST | NLM_F_ACK;

        let mut response = handle.request(req)?;
        while let Some(message) = response.next().await {
            try_nl!(message);
        }
        Ok(())
    }
}
