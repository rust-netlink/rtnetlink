// SPDX-License-Identifier: MIT

use futures_util::stream::StreamExt;
use netlink_packet_core::{NetlinkMessage, NetlinkPayload};
use netlink_packet_route::{neighbour::NeighbourMessage, RouteNetlinkMessage};

use crate::{
    flags::{replacement_flags, DEFAULT_NEW_FLAGS},
    Error, Handle,
};

/// A request using `RTM_NEWNEIGH`.
///
/// This supports adding a neighbour and selecting replacement semantics.
#[derive(Debug, Clone)]
#[must_use]
pub struct NeighbourNewRequest {
    handle: Handle,
    message: NeighbourMessage,
    flags: u16,
}

impl NeighbourNewRequest {
    pub(crate) fn new(handle: Handle, message: NeighbourMessage) -> Self {
        NeighbourNewRequest {
            handle,
            message,
            flags: DEFAULT_NEW_FLAGS,
        }
    }

    /// Replace existing matching neighbor.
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

    /// Execute the request.
    pub async fn execute(self) -> Result<(), Error> {
        let NeighbourNewRequest {
            mut handle,
            message,
            flags,
        } = self;

        let mut req =
            NetlinkMessage::from(RouteNetlinkMessage::NewNeighbour(message));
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

    /// Return a mutable reference to the request message.
    pub fn message_mut(&mut self) -> &mut NeighbourMessage {
        &mut self.message
    }
}
