// SPDX-License-Identifier: MIT

use futures_util::stream::StreamExt;
use netlink_packet_core::NetlinkMessage;
use netlink_packet_route::{route::RouteMessage, RouteNetlinkMessage};

use super::builder::apply_static_defaults;
use crate::{flags::DEFAULT_NEW_FLAGS, try_nl, Error, Handle};

/// A request using `RTM_NEWROUTE`.
///
/// Use [`crate::RouteHandle::add`] for `ip route add`,
/// [`crate::RouteHandle::add_static`] for the static route defaults,
/// [`crate::RouteHandle::replace`] for `ip route replace`, or
/// [`crate::RouteHandle::append`] for `ip route append`.
#[derive(Debug, Clone)]
#[must_use]
pub struct RouteNewRequest {
    handle: Handle,
    message: RouteMessage,
    flags: u16,
}

impl RouteNewRequest {
    pub(crate) fn new(handle: Handle, message: RouteMessage) -> Self {
        RouteNewRequest {
            handle,
            message,
            flags: DEFAULT_NEW_FLAGS,
        }
    }

    pub(crate) fn new_static(
        handle: Handle,
        mut message: RouteMessage,
    ) -> Self {
        apply_static_defaults(&mut message);
        Self::new(handle, message)
    }

    pub fn message_mut(&mut self) -> &mut RouteMessage {
        &mut self.message
    }

    /// Override the netlink header flags for this request.
    ///
    /// This replaces the flags selected by the [`crate::RouteHandle`]
    /// operation.
    pub fn set_flags(self, flags: u16) -> Self {
        let mut ret = self;
        ret.flags = flags;
        ret
    }

    /// Execute the request.
    pub async fn execute(self) -> Result<(), Error> {
        let RouteNewRequest {
            mut handle,
            message,
            flags,
        } = self;
        let mut req =
            NetlinkMessage::from(RouteNetlinkMessage::NewRoute(message));
        req.header.flags = flags;

        let mut response = handle.request(req)?;
        while let Some(message) = response.next().await {
            try_nl!(message);
        }
        Ok(())
    }
}
