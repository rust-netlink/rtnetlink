// SPDX-License-Identifier: MIT

use futures_util::{
    future::{self, Either},
    stream::{Stream, StreamExt},
    FutureExt,
};
use netlink_packet_core::{NetlinkMessage, NLM_F_DUMP, NLM_F_REQUEST};
use netlink_packet_route::{
    route::{RouteAttribute, RouteMessage, RouteProtocol, RouteType},
    AddressFamily, RouteNetlinkMessage,
};

use crate::{try_rtnl, Error, Handle};

/// A request to dump routes using `RTM_GETROUTE` with `NLM_F_DUMP`.
///
/// The kernel supports filtering route dumps by address family, table,
/// protocol, route type, and output interface when strict checking is enabled.
/// Destination, source, TOS, and scope matching are not supported for dumps.
/// Apply those criteria to the returned stream instead.
#[derive(Debug, Clone)]
#[must_use]
pub struct RouteDumpRequest {
    handle: Handle,
    message: RouteMessage,
}

impl RouteDumpRequest {
    pub(crate) fn new(handle: Handle) -> Self {
        RouteDumpRequest {
            handle,
            message: RouteMessage::default(),
        }
    }

    /// Select the address family handled by the kernel.
    pub fn match_family(mut self, family: AddressFamily) -> Self {
        self.message.header.address_family = family;
        self
    }

    /// Restrict the dump to the given routing table.
    ///
    /// This sets `RTA_TABLE` and therefore also supports table identifiers
    /// greater than 255.
    pub fn match_table(mut self, table: u32) -> Self {
        set_table(&mut self.message, table);
        self
    }

    /// Restrict the dump to routes with the given protocol.
    pub fn match_protocol(mut self, protocol: RouteProtocol) -> Self {
        self.message.header.protocol = protocol;
        self
    }

    /// Restrict the dump to routes with the given route type.
    pub fn match_kind(mut self, kind: RouteType) -> Self {
        self.message.header.kind = kind;
        self
    }

    /// Restrict the dump to routes using the given output interface.
    pub fn match_oif(mut self, ifindex: u32) -> Self {
        set_oif(&mut self.message, ifindex);
        self
    }

    /// Return a mutable reference to the dump request message.
    pub fn message_mut(&mut self) -> &mut RouteMessage {
        &mut self.message
    }

    /// Execute the dump request.
    pub fn execute(
        self,
    ) -> impl Stream<Item = Result<RouteMessage, Error>> + Send {
        let RouteDumpRequest {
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
    req.header.flags = NLM_F_REQUEST | NLM_F_DUMP;
    req
}

fn set_table(message: &mut RouteMessage, table: u32) {
    message
        .attributes
        .retain(|attribute| !matches!(attribute, RouteAttribute::Table(_)));
    message.attributes.push(RouteAttribute::Table(table));
}

fn set_oif(message: &mut RouteMessage, ifindex: u32) {
    message
        .attributes
        .retain(|attribute| !matches!(attribute, RouteAttribute::Oif(_)));
    message.attributes.push(RouteAttribute::Oif(ifindex));
}

#[cfg(test)]
mod tests {
    use netlink_packet_core::NLM_F_DUMP;
    use netlink_packet_route::route::{
        RouteAttribute, RouteProtocol, RouteType,
    };

    use super::*;

    #[test]
    fn dump_sets_dump_flag() {
        let request = request(RouteMessage::default());
        assert_ne!(request.header.flags & NLM_F_DUMP, 0);
    }

    #[test]
    fn table_replaces_existing_filter() {
        let mut message = RouteMessage::default();
        set_table(&mut message, 1);
        set_table(&mut message, 2);

        assert_eq!(message.attributes, vec![RouteAttribute::Table(2)]);
    }

    #[test]
    fn oif_replaces_existing_filter() {
        let mut message = RouteMessage::default();
        set_oif(&mut message, 1);
        set_oif(&mut message, 2);

        assert_eq!(message.attributes, vec![RouteAttribute::Oif(2)]);
    }

    #[test]
    fn header_filters_are_recorded() {
        let mut message = RouteMessage::default();
        message.header.protocol = RouteProtocol::Static;
        message.header.kind = RouteType::Unicast;

        assert_eq!(message.header.protocol, RouteProtocol::Static);
        assert_eq!(message.header.kind, RouteType::Unicast);
    }
}
