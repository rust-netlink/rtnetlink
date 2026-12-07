// SPDX-License-Identifier: MIT

use futures_util::stream::StreamExt;
use netlink_packet_core::NetlinkMessage;
use netlink_packet_route::{address::AddressMessage, RouteNetlinkMessage};

use crate::{flags::DEFAULT_NEW_FLAGS, try_nl, Error, Handle};

/// A request using `RTM_NEWADDRESS`.
///
/// Use [`crate::AddressHandle::add`] for `ip addr add` or
/// [`crate::AddressHandle::replace`] for `ip addr replace`.
#[derive(Debug, Clone)]
#[must_use]
pub struct AddressNewRequest {
    handle: Handle,
    message: AddressMessage,
    flags: u16,
}

impl AddressNewRequest {
    pub(crate) fn new(handle: Handle, message: AddressMessage) -> Self {
        AddressNewRequest {
            handle,
            message,
            flags: DEFAULT_NEW_FLAGS,
        }
    }

    /// Override the netlink header flags for this request.
    ///
    /// This replaces the flags selected by the operation on
    /// [`crate::AddressHandle`].
    pub fn set_flags(self, flags: u16) -> Self {
        let mut ret = self;
        ret.flags = flags;
        ret
    }

    /// Execute the request.
    pub async fn execute(self) -> Result<(), Error> {
        let AddressNewRequest {
            mut handle,
            message,
            flags,
        } = self;
        let mut req =
            NetlinkMessage::from(RouteNetlinkMessage::NewAddress(message));
        req.header.flags = flags;

        let mut response = handle.request(req)?;
        while let Some(message) = response.next().await {
            try_nl!(message);
        }
        Ok(())
    }

    /// Return a mutable reference to the request message.
    pub fn message_mut(&mut self) -> &mut AddressMessage {
        &mut self.message
    }
}
