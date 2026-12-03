// SPDX-License-Identifier: MIT

use futures_util::{
    future::{self, Either},
    stream::{Stream, StreamExt},
    FutureExt,
};
use netlink_packet_core::{NetlinkMessage, NLM_F_DUMP, NLM_F_REQUEST};
use netlink_packet_route::{
    route::{RouteAttribute, RouteMessage},
    RouteNetlinkMessage,
};

use crate::{try_rtnl, Error, Handle};

/// A general `RTM_GETROUTE` request.
///
/// This preserves the historical `get()` behavior: a dump is sent unless the
/// message contains a `Destination` attribute, in which case the kernel is
/// asked for an exact route lookup. New code should prefer the explicit
/// [`RouteHandle::dump`](crate::RouteHandle::dump) and
/// [`RouteHandle::lookup`](crate::RouteHandle::lookup) methods.
#[derive(Debug, Clone)]
#[must_use]
pub struct RouteGetRequest {
    handle: Handle,
    message: RouteMessage,
}

impl RouteGetRequest {
    pub(crate) fn new(handle: Handle, message: RouteMessage) -> Self {
        RouteGetRequest { handle, message }
    }

    /// Return a mutable reference to the request message.
    pub fn message_mut(&mut self) -> &mut RouteMessage {
        &mut self.message
    }

    /// Execute the request.
    pub fn execute(
        self,
    ) -> impl Stream<Item = Result<RouteMessage, Error>> + Send {
        let RouteGetRequest {
            mut handle,
            message,
        } = self;

        let has_dest = message
            .attributes
            .iter()
            .any(|attr| matches!(attr, RouteAttribute::Destination(_)));

        let req = request(message, !has_dest);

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

fn request(
    message: RouteMessage,
    dump: bool,
) -> NetlinkMessage<RouteNetlinkMessage> {
    let mut req = NetlinkMessage::from(RouteNetlinkMessage::GetRoute(message));
    req.header.flags = NLM_F_REQUEST;
    if dump {
        req.header.flags |= NLM_F_DUMP;
    }
    req
}

#[cfg(test)]
mod tests {
    use netlink_packet_core::NLM_F_DUMP;
    use netlink_packet_route::route::{RouteAddress, RouteAttribute};

    use super::*;

    #[test]
    fn destination_switches_legacy_get_to_lookup() {
        let mut message = RouteMessage::default();
        message.attributes.push(RouteAttribute::Destination(
            RouteAddress::Inet(std::net::Ipv4Addr::LOCALHOST),
        ));
        let has_dest = message
            .attributes
            .iter()
            .any(|attr| matches!(attr, RouteAttribute::Destination(_)));

        let dump = request(RouteMessage::default(), true);
        assert_ne!(dump.header.flags & NLM_F_DUMP, 0);

        let lookup = request(message, !has_dest);
        assert_eq!(lookup.header.flags & NLM_F_DUMP, 0);
    }
}
