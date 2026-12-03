// SPDX-License-Identifier: MIT

use futures_util::stream::StreamExt;
use netlink_packet_core::{
    NetlinkMessage, NLM_F_APPEND, NLM_F_EXCL, NLM_F_REPLACE,
};
use netlink_packet_route::{route::RouteMessage, RouteNetlinkMessage};

use super::builder::apply_static_defaults;
use crate::{
    flags::{replacement_flags, DEFAULT_NEW_FLAGS},
    try_nl, Error, Handle,
};

/// A request using `RTM_NEWROUTE`.
///
/// Use [`crate::RouteHandle::add`] for `ip route add`,
/// [`crate::RouteHandle::add_static`] for the static route defaults,
/// [`RouteNewRequest::replace`] for `ip route replace`, or
/// [`RouteNewRequest::append`] for `ip route append`.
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

    /// Replace the existing matching route, or create it if none exists.
    pub fn replace(self) -> Self {
        let mut ret = self;
        ret.flags = replacement_flags(ret.flags);
        ret
    }

    /// Append a route after existing routes with the same prefix and priority.
    ///
    /// This is equivalent to `ip route append`.
    pub fn append(self) -> Self {
        let mut ret = self;
        ret.flags = append_flags(ret.flags);
        ret
    }

    /// Override the netlink header flags for this request.
    ///
    /// This replaces the default flags and any operation flags selected by
    /// [`Self::replace`] or [`Self::append`].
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

fn append_flags(flags: u16) -> u16 {
    (flags & !(NLM_F_EXCL | NLM_F_REPLACE)) | NLM_F_APPEND
}

#[cfg(test)]
mod tests {
    use netlink_packet_core::{
        NLM_F_ACK, NLM_F_APPEND, NLM_F_CREATE, NLM_F_EXCL, NLM_F_REPLACE,
        NLM_F_REQUEST,
    };

    use super::append_flags;
    use crate::flags::{replacement_flags, DEFAULT_NEW_FLAGS};

    const COMMON_FLAGS: u16 = NLM_F_REQUEST | NLM_F_ACK | NLM_F_CREATE;

    #[test]
    fn replace_flags_match_ip_route_replace() {
        assert_eq!(
            replacement_flags(DEFAULT_NEW_FLAGS),
            COMMON_FLAGS | NLM_F_REPLACE
        );
    }

    #[test]
    fn append_flags_match_ip_route_append() {
        assert_eq!(
            append_flags(DEFAULT_NEW_FLAGS),
            COMMON_FLAGS | NLM_F_APPEND
        );
    }

    #[test]
    fn operation_flags_are_idempotent_and_exclusive() {
        let replaced = COMMON_FLAGS | NLM_F_REPLACE;
        let appended = COMMON_FLAGS | NLM_F_APPEND;

        assert_eq!(replacement_flags(replaced), replaced);
        assert_eq!(replacement_flags(appended), replaced);
        assert_eq!(append_flags(appended), appended);
        assert_eq!(append_flags(replaced), appended);

        assert_eq!(replacement_flags(DEFAULT_NEW_FLAGS) & NLM_F_EXCL, 0);
        assert_eq!(append_flags(DEFAULT_NEW_FLAGS) & NLM_F_EXCL, 0);
    }
}
