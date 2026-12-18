// SPDX-License-Identifier: MIT

use futures_util::{
    future::{self, Either},
    stream::{Stream, StreamExt},
    FutureExt,
};
use netlink_packet_core::{NetlinkMessage, NLM_F_REQUEST};
use netlink_packet_route::{
    route::{RouteAttribute, RouteHeader, RouteMessage},
    RouteNetlinkMessage,
};

use crate::{try_rtnl, Error, Handle};

/// A request to look up one route using `RTM_GETROUTE` without `NLM_F_DUMP`.
///
/// The full [`RouteMessage`] is the route lookup key. Build the message with
/// `RouteMessageBuilder::<IpAddr>::new()` or `RouteNextHopBuilder`. The
/// constructor rejects fields reserved for route addition, including the
/// defaults from the add-oriented
/// `RouteMessageBuilder::<IpAddr>::new_static()`.
#[derive(Debug, Clone)]
#[must_use]
pub struct RouteLookupRequest {
    handle: Handle,
    message: RouteMessage,
}

impl RouteLookupRequest {
    pub(crate) fn new(
        handle: Handle,
        message: RouteMessage,
    ) -> Result<Self, Error> {
        validate_lookup_message(&message)?;
        Ok(RouteLookupRequest { handle, message })
    }

    /// Return a mutable reference to the lookup request message.
    ///
    /// [`Self::execute`] validates the message again, so changing it to set
    /// add-only fields causes the request to fail with
    /// [`Error::InvalidRouteLookup`].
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

        match validate_lookup_message(&message) {
            Err(e) => Either::Left(
                future::err::<RouteMessage, Error>(e).into_stream(),
            ),
            Ok(()) => {
                let req = request(message);
                Either::Right(match handle.request(req) {
                    Ok(response) => Either::Left(response.map(move |msg| {
                        Ok(try_rtnl!(msg, RouteNetlinkMessage::NewRoute))
                    })),
                    Err(e) => Either::Right(
                        future::err::<RouteMessage, Error>(e).into_stream(),
                    ),
                })
            }
        }
    }
}

fn validate_lookup_message(message: &RouteMessage) -> Result<(), Error> {
    let mut invalid_fields = Vec::new();

    if message.header.table != RouteHeader::RT_TABLE_UNSPEC {
        invalid_fields.push("table");
    }
    if u8::from(message.header.protocol) != 0 {
        invalid_fields.push("protocol");
    }
    if u8::from(message.header.scope) != 0 {
        invalid_fields.push("scope");
    }
    if u8::from(message.header.kind) != 0 {
        invalid_fields.push("route type");
    }
    if message
        .attributes
        .iter()
        .any(|attribute| matches!(attribute, RouteAttribute::Table(_)))
    {
        invalid_fields.push("RTA_TABLE");
    }

    if invalid_fields.is_empty() {
        Ok(())
    } else {
        Err(Error::InvalidRouteLookup(format!(
            "{} must be unset for a route lookup; use \
             RouteMessageBuilder::<IpAddr>::new() instead of \
             RouteMessageBuilder::<IpAddr>::new_static()",
            invalid_fields.join(", ")
        )))
    }
}

fn request(message: RouteMessage) -> NetlinkMessage<RouteNetlinkMessage> {
    let mut req = NetlinkMessage::from(RouteNetlinkMessage::GetRoute(message));
    req.header.flags = NLM_F_REQUEST;
    req
}

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;

    use netlink_packet_core::NLM_F_DUMP;
    use netlink_packet_route::route::RouteScope;

    use super::*;
    use crate::RouteMessageBuilder;

    #[test]
    fn lookup_does_not_set_dump() {
        let request = request(RouteMessage::default());
        assert_eq!(request.header.flags & NLM_F_DUMP, 0);
    }

    #[test]
    fn neutral_lookup_message_is_valid() {
        let message = RouteMessageBuilder::<Ipv4Addr>::new()
            .destination_prefix(Ipv4Addr::new(192, 0, 2, 1), 32)
            .build();

        assert!(validate_lookup_message(&message).is_ok());
    }

    #[test]
    fn static_route_defaults_are_rejected_for_lookup() {
        let message = RouteMessageBuilder::<Ipv4Addr>::new_static().build();
        let error = validate_lookup_message(&message).unwrap_err();

        assert!(matches!(error, Error::InvalidRouteLookup(_)));
        assert!(error.to_string().contains("new_static"));
    }

    #[test]
    fn nonzero_scope_is_rejected_for_lookup() {
        let mut message = RouteMessage::default();
        message.header.scope = RouteScope::Link;
        let error = validate_lookup_message(&message).unwrap_err();

        assert!(matches!(error, Error::InvalidRouteLookup(_)));
        assert!(error.to_string().contains("scope"));
    }

    #[test]
    fn route_table_attribute_is_rejected_for_lookup() {
        let mut message = RouteMessage::default();
        message.attributes.push(RouteAttribute::Table(100));
        let error = validate_lookup_message(&message).unwrap_err();

        assert!(matches!(error, Error::InvalidRouteLookup(_)));
        assert!(error.to_string().contains("RTA_TABLE"));
    }
}
