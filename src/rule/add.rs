// SPDX-License-Identifier: MIT

use futures_util::stream::StreamExt;
use netlink_packet_core::NetlinkMessage;
use netlink_packet_route::{rule::RuleMessage, RouteNetlinkMessage};

use crate::{
    flags::{replacement_flags, DEFAULT_NEW_FLAGS},
    try_nl, Error, Handle,
};

/// A request using `RTM_NEWRULE`.
///
/// This supports adding a rule and selecting replacement semantics.
#[derive(Debug, Clone)]
#[must_use]
pub struct RuleNewRequest {
    handle: Handle,
    message: RuleMessage,
    flags: u16,
}

impl RuleNewRequest {
    pub(crate) fn new(handle: Handle, message: RuleMessage) -> Self {
        RuleNewRequest {
            handle,
            message,
            flags: DEFAULT_NEW_FLAGS,
        }
    }

    /// Replace existing matching rule.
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
        let RuleNewRequest {
            mut handle,
            message,
            flags,
        } = self;
        let mut req =
            NetlinkMessage::from(RouteNetlinkMessage::NewRule(message));
        req.header.flags = flags;

        let mut response = handle.request(req)?;
        while let Some(message) = response.next().await {
            try_nl!(message);
        }

        Ok(())
    }

    pub fn message_mut(&mut self) -> &mut RuleMessage {
        &mut self.message
    }
}
