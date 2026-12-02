// SPDX-License-Identifier: MIT

use futures_util::stream::StreamExt;
use netlink_packet_core::NetlinkMessage;
use netlink_packet_route::{link::LinkMessage, RouteNetlinkMessage};

use crate::{
    flags::{replacement_flags, DEFAULT_NEW_FLAGS},
    try_nl, Error, Handle,
};

/// A request to create a new link. This is equivalent to the `ip link add`
/// commands.
///
/// A few methods for common actions (creating a veth pair, creating a vlan
/// interface, etc.) are provided, but custom requests can be made using the
/// [`message_mut()`](#method.message_mut) accessor.
#[derive(Debug, Clone)]
#[must_use]
pub struct LinkAddRequest {
    handle: Handle,
    message: LinkMessage,
    flags: u16,
}

impl LinkAddRequest {
    pub(crate) fn new(handle: Handle, message: LinkMessage) -> Self {
        LinkAddRequest {
            handle,
            message,
            flags: DEFAULT_NEW_FLAGS,
        }
    }

    /// Replace existing matching link.
    pub fn replace(self) -> Self {
        let mut ret = self;
        ret.flags = replacement_flags(ret.flags);
        ret
    }

    /// Override the netlink header flags for this request.
    ///
    /// This replaces the default flags and any operation flags selected by
    /// [`Self::replace`].
    pub fn set_flags(self, flags: u16) -> Self {
        let mut ret = self;
        ret.flags = flags;
        ret
    }

    /// Return a mutable reference to the request message.
    pub fn message_mut(&mut self) -> &mut LinkMessage {
        &mut self.message
    }

    /// Execute the request.
    pub async fn execute(self) -> Result<(), Error> {
        let LinkAddRequest {
            mut handle,
            message,
            flags,
        } = self;
        let mut req =
            NetlinkMessage::from(RouteNetlinkMessage::NewLink(message));
        req.header.flags = flags;

        let mut response = handle.request(req)?;
        while let Some(message) = response.next().await {
            try_nl!(message);
        }
        Ok(())
    }
}
