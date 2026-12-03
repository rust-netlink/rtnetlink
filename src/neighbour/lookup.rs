// SPDX-License-Identifier: MIT

use std::net::IpAddr;

use futures_util::{
    future::{self, Either},
    stream::{Stream, StreamExt},
    FutureExt,
};
use netlink_packet_core::{NetlinkMessage, NetlinkPayload, NLM_F_REQUEST};
use netlink_packet_route::{
    neighbour::{
        NeighbourAddress, NeighbourAttribute, NeighbourFlags, NeighbourMessage,
    },
    AddressFamily, RouteNetlinkMessage,
};

use crate::{Error, Handle};

/// A request to look up one neighbour entry using `RTM_GETNEIGH` without
/// `NLM_F_DUMP`.
#[derive(Debug, Clone)]
#[must_use]
pub struct NeighbourLookupRequest {
    handle: Handle,
    message: NeighbourMessage,
}

impl NeighbourLookupRequest {
    pub(crate) fn new(
        handle: Handle,
        ifindex: Option<u32>,
        destination: IpAddr,
        proxy: bool,
    ) -> Self {
        NeighbourLookupRequest {
            handle,
            message: new_query_message(ifindex, destination, proxy),
        }
    }

    /// Restrict the lookup to the given interface index.
    pub fn match_ifindex(mut self, ifindex: u32) -> Self {
        self.message.header.ifindex = ifindex;
        self
    }

    /// Return a mutable reference to the request message.
    pub fn message_mut(&mut self) -> &mut NeighbourMessage {
        &mut self.message
    }

    /// Execute the lookup request.
    pub fn execute(
        self,
    ) -> impl Stream<Item = Result<NeighbourMessage, Error>> + Send {
        let NeighbourLookupRequest {
            mut handle,
            message,
        } = self;

        let req = request(message);

        match handle.request(req) {
            Ok(response) => Either::Left(response.map(move |msg| {
                let msg = msg?;
                let (header, payload) = msg.into_parts();
                match payload {
                    NetlinkPayload::InnerMessage(
                        RouteNetlinkMessage::NewNeighbour(msg),
                    ) => Ok(msg),
                    NetlinkPayload::Error(err) => Err(Error::NetlinkError(err)),
                    _ => Err(Error::UnexpectedMessage(NetlinkMessage::new(
                        header, payload,
                    ))),
                }
            })),
            Err(e) => Either::Right(
                future::err::<NeighbourMessage, Error>(e).into_stream(),
            ),
        }
    }
}

fn request(message: NeighbourMessage) -> NetlinkMessage<RouteNetlinkMessage> {
    let mut req =
        NetlinkMessage::from(RouteNetlinkMessage::GetNeighbour(message));
    req.header.flags = NLM_F_REQUEST;
    req
}

fn new_query_message(
    ifindex: Option<u32>,
    destination: IpAddr,
    proxy: bool,
) -> NeighbourMessage {
    let mut message = NeighbourMessage::default();
    message.header.family = match destination {
        IpAddr::V4(_) => AddressFamily::Inet,
        IpAddr::V6(_) => AddressFamily::Inet6,
    };
    if let Some(ifindex) = ifindex {
        message.header.ifindex = ifindex;
    }
    if proxy {
        message.header.flags = NeighbourFlags::Proxy;
    }
    message.attributes.push(NeighbourAttribute::Destination(
        NeighbourAddress::from(destination),
    ));
    message
}

#[cfg(test)]
mod tests {
    use std::net::{Ipv4Addr, Ipv6Addr};

    use netlink_packet_route::{
        neighbour::{NeighbourAddress, NeighbourAttribute, NeighbourFlags},
        AddressFamily,
    };

    use super::*;

    #[test]
    fn lookup_does_not_set_dump() {
        let request = request(NeighbourMessage::default());
        assert_eq!(request.header.flags & netlink_packet_core::NLM_F_DUMP, 0);
    }

    #[test]
    fn ipv4_query_infers_family_and_sets_fields() {
        let destination = Ipv4Addr::new(192, 0, 2, 1);
        let message = new_query_message(Some(7), destination.into(), false);

        assert_eq!(message.header.family, AddressFamily::Inet);
        assert_eq!(message.header.ifindex, 7);
        assert_eq!(message.header.flags, NeighbourFlags::empty());
        assert_eq!(
            message.attributes,
            vec![NeighbourAttribute::Destination(NeighbourAddress::Inet(
                destination
            ))]
        );
    }

    #[test]
    fn ipv6_proxy_query_omits_ifindex_and_sets_proxy() {
        let destination = Ipv6Addr::LOCALHOST;
        let message = new_query_message(None, destination.into(), true);

        assert_eq!(message.header.family, AddressFamily::Inet6);
        assert_eq!(message.header.ifindex, 0);
        assert_eq!(message.header.flags, NeighbourFlags::Proxy);
        assert_eq!(
            message.attributes,
            vec![NeighbourAttribute::Destination(NeighbourAddress::Inet6(
                destination
            ))]
        );
    }
}
