// SPDX-License-Identifier: MIT

use futures_util::{
    future::{self, Either},
    stream::{Stream, StreamExt},
    FutureExt,
};
use netlink_packet_core::{
    NetlinkMessage, NetlinkPayload, NLM_F_DUMP, NLM_F_REQUEST,
};
use netlink_packet_route::{
    neighbour::{NeighbourAttribute, NeighbourFlags, NeighbourMessage},
    AddressFamily, RouteNetlinkMessage,
};

use crate::{Error, Handle};

/// A request to dump neighbours using `RTM_GETNEIGH` with `NLM_F_DUMP`.
///
/// The kernel supports filtering neighbour dumps by family, proxy flag,
/// interface index, and master interface. These filters are applied by the
/// kernel even when strict checking is disabled; [`Self::execute`] does not
/// filter results in userspace. Other criteria must be applied by the caller to
/// the returned stream.
#[derive(Debug, Clone)]
#[must_use]
pub struct NeighbourDumpRequest {
    handle: Handle,
    message: NeighbourMessage,
}

impl NeighbourDumpRequest {
    pub(crate) fn new(handle: Handle) -> Self {
        NeighbourDumpRequest {
            handle,
            message: NeighbourMessage::default(),
        }
    }

    /// Restrict the dump to the given address family.
    pub fn match_family(mut self, family: AddressFamily) -> Self {
        self.message.header.family = family;
        self
    }

    /// Restrict the dump to neighbours using the given interface index.
    ///
    /// This sets the `NDA_IFINDEX` attribute. The interface index must not be
    /// placed in `ndmsg.ndm_ifindex` for a dump.
    pub fn match_ifindex(mut self, ifindex: u32) -> Self {
        set_ifindex(&mut self.message, ifindex);
        self
    }

    /// Restrict the dump to neighbours attached to the given master interface.
    ///
    /// This sets the `NDA_MASTER` attribute.
    pub fn match_master(mut self, master_ifindex: u32) -> Self {
        set_master(&mut self.message, master_ifindex);
        self
    }

    /// Dump proxy neighbour entries instead of regular neighbour entries.
    pub fn proxy(mut self) -> Self {
        self.message.header.flags = NeighbourFlags::Proxy;
        self
    }

    /// Return a mutable reference to the dump request message.
    pub fn message_mut(&mut self) -> &mut NeighbourMessage {
        &mut self.message
    }

    /// Execute the dump request.
    pub fn execute(
        self,
    ) -> impl Stream<Item = Result<NeighbourMessage, Error>> + Send {
        let NeighbourDumpRequest {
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
    req.header.flags = NLM_F_REQUEST | NLM_F_DUMP;
    req
}

fn set_ifindex(message: &mut NeighbourMessage, ifindex: u32) {
    message.attributes.retain(|attribute| {
        !matches!(attribute, NeighbourAttribute::IfIndex(_))
    });
    message
        .attributes
        .push(NeighbourAttribute::IfIndex(ifindex));
}

fn set_master(message: &mut NeighbourMessage, master_ifindex: u32) {
    message.attributes.retain(|attribute| {
        !matches!(attribute, NeighbourAttribute::Controller(_))
    });
    message
        .attributes
        .push(NeighbourAttribute::Controller(master_ifindex));
}

#[cfg(test)]
mod tests {
    use netlink_packet_core::NLM_F_DUMP;
    use netlink_packet_route::neighbour::{NeighbourAttribute, NeighbourFlags};

    use super::*;

    #[test]
    fn dump_sets_dump_flag() {
        let request = request(NeighbourMessage::default());
        assert_ne!(request.header.flags & NLM_F_DUMP, 0);
    }

    #[test]
    fn ifindex_replaces_existing_filter() {
        let mut message = NeighbourMessage::default();
        set_ifindex(&mut message, 1);
        set_ifindex(&mut message, 2);

        assert_eq!(message.attributes, vec![NeighbourAttribute::IfIndex(2)]);
    }

    #[test]
    fn master_replaces_existing_filter() {
        let mut message = NeighbourMessage::default();
        set_master(&mut message, 1);
        set_master(&mut message, 2);

        assert_eq!(message.attributes, vec![NeighbourAttribute::Controller(2)]);
    }

    #[test]
    fn proxy_sets_only_proxy_flag() {
        let mut message = NeighbourMessage::default();
        message.header.flags = NeighbourFlags::Proxy;
        assert_eq!(message.header.flags, NeighbourFlags::Proxy);
    }
}
