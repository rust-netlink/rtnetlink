// SPDX-License-Identifier: MIT

use futures_util::{
    future::{self, Either},
    stream::{Stream, StreamExt},
    FutureExt,
};
use netlink_packet_core::{NetlinkMessage, NLM_F_DUMP, NLM_F_REQUEST};
use netlink_packet_route::{
    link::{InfoKind, LinkAttribute, LinkExtentMask, LinkInfo, LinkMessage},
    AddressFamily, RouteNetlinkMessage,
};

use crate::{try_rtnl, Error, Handle};

/// A request to dump links using `RTM_GETLINK` with `NLM_F_DUMP`.
///
/// The kernel supports filtering link dumps by master interface and link
/// kind. These filters are applied by the kernel even when strict checking is
/// disabled; [`Self::execute`] does not filter results in userspace. Other
/// criteria must be applied by the caller to the returned stream.
#[derive(Debug, Clone)]
#[must_use]
pub struct LinkDumpRequest {
    handle: Handle,
    message: LinkMessage,
}

impl LinkDumpRequest {
    pub(crate) fn new(handle: Handle) -> Self {
        LinkDumpRequest {
            handle,
            message: LinkMessage::default(),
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
        set_ext_mask(&mut self.message, filter_mask);
        self
    }

    /// Restrict the dump to links attached to the given master interface.
    ///
    /// This sets `IFLA_MASTER` and is applied by the kernel.
    pub fn match_master(mut self, master_ifindex: u32) -> Self {
        set_controller(&mut self.message, master_ifindex);
        self
    }

    /// Restrict the dump to links of the given kind.
    ///
    /// This sets the `IFLA_INFO_KIND` attribute and is applied by the kernel.
    pub fn match_kind(mut self, kind: InfoKind) -> Self {
        set_kind(&mut self.message, kind);
        self
    }

    /// Return a mutable reference to the dump request message.
    pub fn message_mut(&mut self) -> &mut LinkMessage {
        &mut self.message
    }

    /// Execute the dump request.
    pub fn execute(
        self,
    ) -> impl Stream<Item = Result<LinkMessage, Error>> + Send {
        let LinkDumpRequest {
            mut handle,
            message,
        } = self;

        let req = request(message);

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

fn set_kind(message: &mut LinkMessage, kind: InfoKind) {
    message
        .attributes
        .retain(|attribute| !matches!(attribute, LinkAttribute::LinkInfo(_)));
    message
        .attributes
        .push(LinkAttribute::LinkInfo(vec![LinkInfo::Kind(kind)]));
}

fn set_controller(message: &mut LinkMessage, ifindex: u32) {
    message
        .attributes
        .retain(|attribute| !matches!(attribute, LinkAttribute::Controller(_)));
    message.attributes.push(LinkAttribute::Controller(ifindex));
}

fn set_ext_mask(message: &mut LinkMessage, filter_mask: Vec<LinkExtentMask>) {
    message
        .attributes
        .retain(|attribute| !matches!(attribute, LinkAttribute::ExtMask(_)));
    message.attributes.push(LinkAttribute::ExtMask(filter_mask));
}

fn request(message: LinkMessage) -> NetlinkMessage<RouteNetlinkMessage> {
    let mut req = NetlinkMessage::from(RouteNetlinkMessage::GetLink(message));
    req.header.flags = NLM_F_REQUEST | NLM_F_DUMP;
    req
}

#[cfg(test)]
mod tests {
    use netlink_packet_core::NLM_F_DUMP;
    use netlink_packet_route::link::{
        InfoKind, LinkAttribute, LinkExtentMask, LinkInfo,
    };

    use super::*;

    fn message() -> LinkMessage {
        LinkMessage::default()
    }

    #[test]
    fn dump_sets_dump_flag() {
        let request = request(LinkMessage::default());
        assert_ne!(request.header.flags & NLM_F_DUMP, 0);
    }

    #[test]
    fn master_replaces_existing_filter() {
        let mut message = message();
        set_controller(&mut message, 1);
        set_controller(&mut message, 2);

        assert_eq!(message.attributes, vec![LinkAttribute::Controller(2)]);
    }

    #[test]
    fn kind_replaces_existing_filter() {
        let mut message = message();
        message
            .attributes
            .push(LinkAttribute::LinkInfo(vec![LinkInfo::Kind(
                InfoKind::Dummy,
            )]));
        message
            .attributes
            .push(LinkAttribute::LinkInfo(vec![LinkInfo::Kind(
                InfoKind::Veth,
            )]));

        set_kind(&mut message, InfoKind::Bond);

        assert_eq!(
            message.attributes,
            vec![LinkAttribute::LinkInfo(vec![LinkInfo::Kind(
                InfoKind::Bond
            )])]
        );
    }

    #[test]
    fn ext_mask_replaces_existing_value() {
        let mut message = message();
        set_ext_mask(&mut message, vec![LinkExtentMask::Brvlan]);
        set_ext_mask(&mut message, vec![LinkExtentMask::BrvlanCompressed]);

        assert_eq!(
            message.attributes,
            vec![LinkAttribute::ExtMask(vec![
                LinkExtentMask::BrvlanCompressed
            ])]
        );
    }
}
