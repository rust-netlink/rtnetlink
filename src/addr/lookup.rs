// SPDX-License-Identifier: MIT

use std::net::Ipv6Addr;

use futures_util::{
    future::{self, Either},
    stream::{Stream, StreamExt},
    FutureExt,
};
use netlink_packet_core::{NetlinkMessage, NLM_F_REQUEST};
use netlink_packet_route::{
    address::{AddressAttribute, AddressMessage},
    AddressFamily, RouteNetlinkMessage,
};

use crate::{try_rtnl, Error, Handle};

/// A request to look up one IPv6 address using `RTM_GETADDR` without
/// `NLM_F_DUMP`.
///
/// IPv4 does not provide a single-address `RTM_GETADDR` operation. Use
/// [`AddressHandle::dump`](crate::AddressHandle::dump) for IPv4 addresses.
#[derive(Debug, Clone)]
#[must_use]
pub struct AddressLookupRequest {
    handle: Handle,
    message: AddressMessage,
}

impl AddressLookupRequest {
    pub(crate) fn new(handle: Handle, address: Ipv6Addr) -> Self {
        AddressLookupRequest {
            handle,
            message: new_query_message(address),
        }
    }

    /// Restrict the lookup to the given interface index.
    pub fn match_ifindex(mut self, ifindex: u32) -> Self {
        self.message.header.index = ifindex;
        self
    }

    /// Return a mutable reference to the request message.
    ///
    /// The kernel rejects unsupported attributes and nonzero prefix lengths
    /// when strict checking is enabled.
    pub fn message_mut(&mut self) -> &mut AddressMessage {
        &mut self.message
    }

    /// Execute the lookup request.
    pub fn execute(
        self,
    ) -> impl Stream<Item = Result<AddressMessage, Error>> + Send {
        let AddressLookupRequest {
            mut handle,
            message,
        } = self;

        let req = request(message);

        match handle.request(req) {
            Ok(response) => Either::Left(response.map(move |msg| {
                Ok(try_rtnl!(msg, RouteNetlinkMessage::NewAddress))
            })),
            Err(e) => Either::Right(
                future::err::<AddressMessage, Error>(e).into_stream(),
            ),
        }
    }
}

fn request(message: AddressMessage) -> NetlinkMessage<RouteNetlinkMessage> {
    let mut req =
        NetlinkMessage::from(RouteNetlinkMessage::GetAddress(message));
    req.header.flags = NLM_F_REQUEST;
    req
}

fn new_query_message(address: Ipv6Addr) -> AddressMessage {
    let mut message = AddressMessage::default();
    message.header.family = AddressFamily::Inet6;
    message.header.prefix_len = 0;
    message
        .attributes
        .push(AddressAttribute::Address(address.into()));
    message
}

#[cfg(test)]
mod tests {
    use std::net::Ipv6Addr;

    use netlink_packet_core::NLM_F_DUMP;
    use netlink_packet_route::{address::AddressAttribute, AddressFamily};

    use super::*;

    #[test]
    fn lookup_does_not_set_dump() {
        let request = request(AddressMessage::default());
        assert_eq!(request.header.flags & NLM_F_DUMP, 0);
    }

    #[test]
    fn query_uses_ipv6_get_header() {
        let address = Ipv6Addr::LOCALHOST;
        let message = new_query_message(address);

        assert_eq!(message.header.family, AddressFamily::Inet6);
        assert_eq!(message.header.index, 0);
        assert_eq!(message.header.prefix_len, 0);
        assert_eq!(
            message.attributes,
            vec![AddressAttribute::Address(address.into())]
        );
    }
}
