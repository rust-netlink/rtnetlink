// SPDX-License-Identifier: MIT

use futures_util::{
    future::{self, Either},
    stream::{Stream, StreamExt},
    FutureExt,
};
use netlink_packet_core::{NetlinkMessage, NLM_F_REQUEST};
use netlink_packet_route::{route::RouteMessage, RouteNetlinkMessage};

use crate::{try_rtnl, Error, Handle};

/// A request to look up one route using `RTM_GETROUTE` without `NLM_F_DUMP`.
///
/// The full [`RouteMessage`] is the route lookup key. Build the message with
/// `RouteMessageBuilder::new()` or `RouteNextHopBuilder`. Do not use the
/// add-oriented `RouteMessageBuilder::new_static()`: with
/// `NETLINK_GET_STRICT_CHK`, the kernel rejects nonzero table, protocol, and
/// kind values in a lookup request.
#[derive(Debug, Clone)]
#[must_use]
pub struct RouteLookupRequest {
    handle: Handle,
    message: RouteMessage,
}

impl RouteLookupRequest {
    pub(crate) fn new(handle: Handle, message: RouteMessage) -> Self {
        RouteLookupRequest { handle, message }
    }

    /// Return a mutable reference to the lookup request message.
    pub fn message_mut(&mut self) -> &mut RouteMessage {
        &mut self.message
    }

    /// Execute the lookup request.
    pub fn execute(
        self,
    ) -> impl Stream<Item = Result<RouteMessage, Error>> + Send {
        let RouteLookupRequest {
            mut handle,
            message,
        } = self;

        let req = request(message);

        match handle.request(req) {
            Ok(response) => Either::Left(response.map(move |msg| {
                Ok(try_rtnl!(msg, RouteNetlinkMessage::NewRoute))
            })),
            Err(e) => Either::Right(
                future::err::<RouteMessage, Error>(e).into_stream(),
            ),
        }
    }
}

fn request(message: RouteMessage) -> NetlinkMessage<RouteNetlinkMessage> {
    let mut req = NetlinkMessage::from(RouteNetlinkMessage::GetRoute(message));
    req.header.flags = NLM_F_REQUEST;
    req
}

#[cfg(test)]
mod tests {
    use netlink_packet_core::NLM_F_DUMP;

    use super::*;

    #[test]
    fn lookup_does_not_set_dump() {
        let request = request(RouteMessage::default());
        assert_eq!(request.header.flags & NLM_F_DUMP, 0);
    }
}
