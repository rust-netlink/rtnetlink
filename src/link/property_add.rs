// SPDX-License-Identifier: MIT

use futures_util::stream::StreamExt;
use netlink_packet_core::{NetlinkMessage, NetlinkPayload, NLM_F_APPEND};
use netlink_packet_route::{link::LinkMessage, RouteNetlinkMessage};

use crate::{flags::DEFAULT_NEW_FLAGS, Error, Handle};

#[derive(Debug, Clone)]
#[must_use]
pub struct LinkNewPropRequest {
    handle: Handle,
    message: LinkMessage,
    flags: u16,
}

impl LinkNewPropRequest {
    pub(crate) fn new(handle: Handle, message: LinkMessage) -> Self {
        LinkNewPropRequest {
            handle,
            message,
            flags: DEFAULT_NEW_FLAGS | NLM_F_APPEND,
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

    /// Execute the request
    pub async fn execute(self) -> Result<(), Error> {
        let LinkNewPropRequest {
            mut handle,
            message,
            flags,
        } = self;
        let mut req =
            NetlinkMessage::from(RouteNetlinkMessage::NewLinkProp(message));
        req.header.flags = flags;

        let mut response = handle.request(req)?;
        while let Some(message) = response.next().await {
            let message = message?;
            if let NetlinkPayload::Error(err) = message.payload {
                return Err(Error::NetlinkError(err));
            }
        }
        Ok(())
    }

    /// Return a mutable reference to the request
    pub fn message_mut(&mut self) -> &mut LinkMessage {
        &mut self.message
    }
}
