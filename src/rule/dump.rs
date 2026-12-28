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

use crate::{dump_stream::parse_dump_stream, try_rtnl, Error, Handle};

/// A request to dump route rules using `RTM_GETRULE` with `NLM_F_DUMP`.
///
/// The request defaults to the IPv4 address family. Use
/// [`RuleDumpRequest::match_family`] to select another family or
/// [`AddressFamily::Unspec`] to dump all supported families. The kernel applies
/// this family filter even when strict checking is disabled; [`Self::execute`]
/// does not filter results in userspace.
#[derive(Debug, Clone)]
#[must_use]
pub struct RuleDumpRequest {
    handle: Handle,
    message: RuleMessage,
}

impl RuleDumpRequest {
    pub(crate) fn new(handle: Handle) -> Self {
        RuleDumpRequest {
            handle,
            message: new_query_message(),
        }
    }

    /// Select the address family.
    ///
    /// The request defaults to [`AddressFamily::Inet`]. Set
    /// [`AddressFamily::Unspec`] to dump all supported families.
    pub fn match_family(mut self, family: AddressFamily) -> Self {
        self.message.header.family = family;
        self
    }

    /// Return a mutable reference to the dump request message.
    pub fn message_mut(&mut self) -> &mut RuleMessage {
        &mut self.message
    }

    /// Execute the dump request.
    ///
    /// If the kernel reports an interrupted or inconsistent dump
    /// (`NLM_F_DUMP_INTR`) or messages are lost (`NLMSG_OVERRUN`), the stream
    /// yields [`Error::IncompleteDump`]. Discard any entries already yielded
    /// and retry the dump.
    pub fn execute(
        self,
    ) -> impl Stream<Item = Result<RuleMessage, Error>> + Send {
        let RuleDumpRequest { handle, message } = self;

        let req = request(message);

        match handle.request(req) {
            Ok(response) => {
                Either::Left(parse_dump_stream(response).map(move |msg| {
                    Ok(try_rtnl!(msg, RouteNetlinkMessage::NewRule))
                }))
            }
            Err(e) => Either::Right(
                future::err::<RuleMessage, Error>(e).into_stream(),
            ),
        }
    }
}

fn request(message: RuleMessage) -> NetlinkMessage<RouteNetlinkMessage> {
    let mut req = NetlinkMessage::from(RouteNetlinkMessage::GetRule(message));
    req.header.flags = NLM_F_REQUEST | NLM_F_DUMP;
    req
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

    #[test]
    fn dump_sets_dump_flag() {
        let req = request(new_query_message());
        assert_ne!(req.header.flags & NLM_F_DUMP, 0);
    }
}
