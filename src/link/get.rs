// SPDX-License-Identifier: MIT

use futures_util::{
    future::{self, Either},
    stream::{Stream, StreamExt},
    FutureExt,
};
use netlink_packet_core::{NetlinkMessage, NLM_F_DUMP, NLM_F_REQUEST};
use netlink_packet_route::{
    link::{LinkAttribute, LinkExtentMask, LinkMessage},
    AddressFamily, RouteNetlinkMessage,
};

use crate::{try_rtnl, Error, Handle};

/// A general `RTM_GETLINK` request.
///
/// Without a selector this is a dump. Calling
/// [`LinkGetRequest::match_ifindex`] or [`LinkGetRequest::match_name`] turns
/// it into an exact link lookup. This preserves the historical `get()` API;
/// new code should prefer [`LinkHandle::dump`](crate::LinkHandle::dump) or the
/// selector methods explicitly.
#[derive(Debug, Clone)]
#[must_use]
pub struct LinkGetRequest {
    handle: Handle,
    message: LinkMessage,
    dump: bool,
}

impl LinkGetRequest {
    pub(crate) fn new(handle: Handle) -> Self {
        LinkGetRequest {
            handle,
            message: LinkMessage::default(),
            dump: true,
        }
    }

    /// Set `IFLA_EXT_MASK` and the interface family of the request.
    ///
    /// This controls which extended link information the kernel returns. It is
    /// not a matching criterion.
    pub fn set_filter_mask(
        mut self,
        family: AddressFamily,
        filter_mask: Vec<LinkExtentMask>,
    ) -> Self {
        self.message.header.interface_family = family;
        self.message.attributes.retain(|attribute| {
            !matches!(attribute, LinkAttribute::ExtMask(_))
        });
        self.message
            .attributes
            .push(LinkAttribute::ExtMask(filter_mask));
        self
    }

    /// Look up a link by interface index.
    pub fn match_ifindex(mut self, ifindex: u32) -> Self {
        self.dump = false;
        self.message.header.index = ifindex;
        self
    }

    /// Look up a link by name.
    pub fn match_name(mut self, name: impl Into<String>) -> Self {
        self.dump = false;
        self.message
            .attributes
            .retain(|attribute| !matches!(attribute, LinkAttribute::IfName(_)));
        self.message
            .attributes
            .push(LinkAttribute::IfName(name.into()));
        self
    }

    /// Return a mutable reference to the request message.
    pub fn message_mut(&mut self) -> &mut LinkMessage {
        &mut self.message
    }

    /// Execute the request.
    pub fn execute(
        self,
    ) -> impl Stream<Item = Result<LinkMessage, Error>> + Send {
        let LinkGetRequest {
            mut handle,
            message,
            dump,
        } = self;

        let req = request(message, dump);

        match handle.request(req) {
            Ok(response) => Either::Left(response.map(move |msg| {
                Ok(try_rtnl!(msg, RouteNetlinkMessage::NewLink))
            })),
            Err(e) => Either::Right(
                future::err::<LinkMessage, Error>(e).into_stream(),
            ),
        }
    }
}

fn request(
    message: LinkMessage,
    dump: bool,
) -> NetlinkMessage<RouteNetlinkMessage> {
    let mut req = NetlinkMessage::from(RouteNetlinkMessage::GetLink(message));
    req.header.flags = NLM_F_REQUEST;
    if dump {
        req.header.flags |= NLM_F_DUMP;
    }
    req
}

#[cfg(test)]
mod tests {
    use netlink_packet_core::NLM_F_DUMP;

    use super::*;

    #[test]
    fn dump_flag_matches_request_mode() {
        let dump = request(LinkMessage::default(), true);
        assert_ne!(dump.header.flags & NLM_F_DUMP, 0);

        let lookup = request(LinkMessage::default(), false);
        assert_eq!(lookup.header.flags & NLM_F_DUMP, 0);
    }
}
