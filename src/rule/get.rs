// SPDX-License-Identifier: MIT

use futures_util::{
    future::{self, Either},
    stream::{Stream, StreamExt},
    FutureExt,
};
use netlink_packet_core::{NetlinkMessage, NLM_F_DUMP, NLM_F_REQUEST};
use netlink_packet_route::{
    route::RouteHeader,
    rule::{RuleAction, RuleMessage},
    AddressFamily, RouteNetlinkMessage,
};

use crate::{try_rtnl, Error, Handle};

#[derive(Debug, Clone)]
#[must_use]
pub struct RuleGetRequest {
    handle: Handle,
    message: RuleMessage,
}

impl RuleGetRequest {
    pub(crate) fn new(handle: Handle) -> Self {
        RuleGetRequest {
            handle,
            message: new_query_message(),
        }
    }

    /// Return only rules with the given address family.
    pub fn match_family(mut self, family: AddressFamily) -> Self {
        self.message.header.family = family;
        self
    }

    pub fn message_mut(&mut self) -> &mut RuleMessage {
        &mut self.message
    }

    pub fn execute(
        self,
    ) -> impl Stream<Item = Result<RuleMessage, Error>> + Send {
        let RuleGetRequest {
            mut handle,
            message,
        } = self;

        let mut req =
            NetlinkMessage::from(RouteNetlinkMessage::GetRule(message));
        req.header.flags = NLM_F_REQUEST | NLM_F_DUMP;

        match handle.request(req) {
            Ok(response) => Either::Left(response.map(move |msg| {
                Ok(try_rtnl!(msg, RouteNetlinkMessage::NewRule))
            })),
            Err(e) => Either::Right(
                future::err::<RuleMessage, Error>(e).into_stream(),
            ),
        }
    }
}

fn new_query_message() -> RuleMessage {
    let mut message = RuleMessage::default();
    message.header.family = AddressFamily::Inet;
    message.header.dst_len = 0;
    message.header.src_len = 0;
    message.header.tos = 0;
    message.header.action = RuleAction::Unspec;
    message.header.table = RouteHeader::RT_TABLE_UNSPEC;
    message
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_defaults_to_ipv4() {
        assert_eq!(new_query_message().header.family, AddressFamily::Inet);
    }
}
