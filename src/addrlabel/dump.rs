// SPDX-License-Identifier: MIT

use futures_util::{
    future::{self, Either},
    stream::{Stream, StreamExt},
    FutureExt,
};
use netlink_packet_core::{NetlinkMessage, NLM_F_DUMP, NLM_F_REQUEST};
use netlink_packet_route::{
    addrlabel::AddrLabelMessage, AddressFamily, RouteNetlinkMessage,
};

use crate::{dump_stream::parse_dump_stream, try_rtnl, Error, Handle};

#[derive(Debug, Clone)]
#[must_use]
pub struct AddrLabelDumpRequest {
    handle: Handle,
    message: AddrLabelMessage,
}

impl AddrLabelDumpRequest {
    pub(crate) fn new(handle: Handle) -> Self {
        AddrLabelDumpRequest {
            handle,
            message: new_query_message(),
        }
    }

    pub fn message_mut(&mut self) -> &mut AddrLabelMessage {
        &mut self.message
    }

    /// Execute the request
    ///
    /// If the kernel reports an interrupted or inconsistent dump
    /// (`NLM_F_DUMP_INTR`) or messages are lost (`NLMSG_OVERRUN`), the stream
    /// yields [`Error::IncompleteDump`]. Discard any entries already yielded
    /// and retry the dump.
    pub fn execute(
        self,
    ) -> impl Stream<Item = Result<AddrLabelMessage, Error>> + Send {
        let AddrLabelDumpRequest { handle, message } = self;

        let mut req =
            NetlinkMessage::from(RouteNetlinkMessage::GetAddrLabel(message));
        req.header.flags = NLM_F_REQUEST | NLM_F_DUMP;

        match handle.request(req) {
            Ok(response) => {
                Either::Left(parse_dump_stream(response).map(move |msg| {
                    Ok(try_rtnl!(msg, RouteNetlinkMessage::NewAddrLabel))
                }))
            }
            Err(e) => Either::Right(
                future::err::<AddrLabelMessage, Error>(e).into_stream(),
            ),
        }
    }
}

fn new_query_message() -> AddrLabelMessage {
    let mut message = AddrLabelMessage::default();
    message.header.family = AddressFamily::Inet6;
    message
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_defaults_to_ipv6() {
        assert_eq!(new_query_message().header.family, AddressFamily::Inet6);
    }
}
