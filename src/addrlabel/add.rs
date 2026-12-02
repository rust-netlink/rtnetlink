// SPDX-License-Identifier: MIT

use futures_util::stream::StreamExt;
use netlink_packet_core::NetlinkMessage;
use netlink_packet_route::{addrlabel::AddrLabelMessage, RouteNetlinkMessage};

use crate::{flags::DEFAULT_NEW_FLAGS, try_nl, Error, Handle};

/// A request to create a new address label. This is equivalent to the
/// `ip addrlabel add` command.
#[derive(Debug, Clone)]
#[must_use]
pub struct AddrLabelAddRequest {
    handle: Handle,
    message: AddrLabelMessage,
    flags: u16,
}

impl AddrLabelAddRequest {
    pub(crate) fn new(handle: Handle, message: AddrLabelMessage) -> Self {
        AddrLabelAddRequest {
            handle,
            message,
            flags: DEFAULT_NEW_FLAGS,
        }
    }

    /// Override the netlink header flags for this request.
    ///
    /// This replaces the default flags.
    pub fn set_flags(self, flags: u16) -> Self {
        let mut ret = self;
        ret.flags = flags;
        ret
    }

    /// Execute the request.
    pub async fn execute(self) -> Result<(), Error> {
        let AddrLabelAddRequest {
            mut handle,
            message,
            flags,
        } = self;
        let mut req =
            NetlinkMessage::from(RouteNetlinkMessage::NewAddrLabel(message));
        req.header.flags = flags;

        let mut response = handle.request(req)?;
        while let Some(message) = response.next().await {
            try_nl!(message);
        }

        Ok(())
    }

    pub fn message_mut(&mut self) -> &mut AddrLabelMessage {
        &mut self.message
    }
}
