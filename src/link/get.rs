// SPDX-License-Identifier: MIT

use futures_util::{
    future::{self, Either},
    stream::{Stream, StreamExt},
    FutureExt,
};
use netlink_packet_core::{NetlinkMessage, NLM_F_DUMP, NLM_F_REQUEST};
use netlink_packet_route::{
    link::{InfoKind, LinkAttribute, LinkExtMask, LinkInfo, LinkMessage},
    AddressFamily, RouteNetlinkMessage,
};

use crate::{
    dump_filter::FilterDump, dump_stream::parse_dump_stream, try_rtnl, Error,
    Handle,
};

/// A general `RTM_GETLINK` request.
///
/// Without a selector this is a dump. Calling
/// [`LinkGetRequest::match_ifindex`] or [`LinkGetRequest::match_name`] turns
/// it into an exact link lookup.
///
/// The kernel supports filtering link dumps by master interface and link kind.
/// Those filters are sent to the kernel for dump requests. When combined with
/// an exact name or interface-index lookup, they are checked in userspace
/// because the exact `RTM_GETLINK` request does not accept them as filters.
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
        filter_mask: LinkExtMask,
    ) -> Self {
        self.message.header.interface_family = family;
        set_ext_mask(&mut self.message, filter_mask);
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

    /// Restrict the request to links attached to the given master interface.
    ///
    /// For dumps, this sets `IFLA_MASTER` and is applied by the kernel. For an
    /// exact name or interface-index lookup, this is checked in userspace.
    pub fn match_master(mut self, master_ifindex: u32) -> Self {
        set_controller(&mut self.message, master_ifindex);
        self
    }

    /// Restrict the request to links of the given kind.
    ///
    /// For dumps, this sets the `IFLA_INFO_KIND` attribute and is applied by
    /// the kernel. For an exact name or interface-index lookup, this is checked
    /// in userspace.
    pub fn match_kind(mut self, kind: InfoKind) -> Self {
        set_kind(&mut self.message, kind);
        self
    }

    /// Return a mutable reference to the request message.
    ///
    /// Mutating the message does not change whether the request is a dump or
    /// an exact lookup. Use [`Self::match_name`] or [`Self::match_ifindex`] to
    /// select an exact lookup.
    pub fn message_mut(&mut self) -> &mut LinkMessage {
        &mut self.message
    }

    /// Execute the request.
    ///
    /// For dumps, if the kernel reports an interrupted or inconsistent dump
    /// (`NLM_F_DUMP_INTR`) or messages are lost (`NLMSG_OVERRUN`), the stream
    /// yields [`Error::IncompleteDump`]. Discard any entries already yielded
    /// and retry the dump.
    pub fn execute(
        self,
    ) -> impl Stream<Item = Result<LinkMessage, Error>> + Send {
        let LinkGetRequest {
            handle,
            mut message,
            dump,
        } = self;

        let filter = if dump {
            None
        } else {
            let filter = LinkLookupFilter::from_message(&message);
            remove_dump_only_filters(&mut message);
            Some(filter)
        };

        let req = request(message, dump);

        match handle.request(req) {
            Ok(response) => {
                let response = parse_dump_stream(response).map(|msg| {
                    Ok::<LinkMessage, Error>(try_rtnl!(
                        msg,
                        RouteNetlinkMessage::NewLink
                    ))
                });
                Either::Left(match filter {
                    Some(filter) => Either::Left(FilterDump::new(
                        response,
                        move |message: &LinkMessage| {
                            Ok::<bool, Error>(filter.matches(message))
                        },
                    )),
                    None => Either::Right(response),
                })
            }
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

fn set_ext_mask(message: &mut LinkMessage, filter_mask: LinkExtMask) {
    message
        .attributes
        .retain(|attribute| !matches!(attribute, LinkAttribute::ExtMask(_)));
    message.attributes.push(LinkAttribute::ExtMask(filter_mask));
}

fn remove_dump_only_filters(message: &mut LinkMessage) {
    message.attributes.retain(|attribute| {
        !matches!(
            attribute,
            LinkAttribute::Controller(_) | LinkAttribute::LinkInfo(_)
        )
    });
}

#[derive(Debug, Clone)]
struct LinkLookupFilter {
    name: Option<String>,
    ifindex: Option<u32>,
    master: Option<u32>,
    kind: Option<InfoKind>,
}

impl LinkLookupFilter {
    fn from_message(message: &LinkMessage) -> Self {
        let name =
            message.attributes.iter().rev().find_map(
                |attribute| match attribute {
                    LinkAttribute::IfName(name) => Some(name.clone()),
                    _ => None,
                },
            );
        let master = message
            .attributes
            .iter()
            .rev()
            .find_map(|attribute| match attribute {
                LinkAttribute::Controller(ifindex) => Some(*ifindex),
                _ => None,
            })
            .filter(|ifindex| *ifindex != 0);
        let kind =
            message
                .attributes
                .iter()
                .find_map(|attribute| match attribute {
                    LinkAttribute::LinkInfo(infos) => {
                        infos.iter().find_map(|info| match info {
                            LinkInfo::Kind(kind) => Some(kind.clone()),
                            _ => None,
                        })
                    }
                    _ => None,
                });
        let ifindex =
            (message.header.index != 0).then_some(message.header.index);

        Self {
            name,
            ifindex,
            master,
            kind,
        }
    }

    fn matches(&self, message: &LinkMessage) -> bool {
        if let Some(name) = &self.name {
            if !message.attributes.iter().any(|attribute| {
                matches!(attribute, LinkAttribute::IfName(actual) if actual == name)
            }) {
                return false;
            }
        }

        if let Some(ifindex) = self.ifindex {
            if message.header.index != ifindex {
                return false;
            }
        }

        if let Some(master) = self.master {
            if !message.attributes.iter().any(|attribute| {
                matches!(attribute, LinkAttribute::Controller(actual) if *actual == master)
            }) {
                return false;
            }
        }

        if let Some(kind) = &self.kind {
            if !message.attributes.iter().any(|attribute| {
                matches!(attribute, LinkAttribute::LinkInfo(infos) if infos.iter().any(|info| matches!(info, LinkInfo::Kind(actual) if actual == kind)))
            }) {
                return false;
            }
        }

        true
    }
}

#[cfg(test)]
mod tests {
    use netlink_packet_core::NLM_F_DUMP;
    use netlink_packet_route::link::{
        InfoKind, LinkAttribute, LinkExtMask, LinkInfo,
    };

    use super::*;

    #[test]
    fn dump_flag_matches_request_mode() {
        let dump = request(LinkMessage::default(), true);
        assert_ne!(dump.header.flags & NLM_F_DUMP, 0);

        let lookup = request(LinkMessage::default(), false);
        assert_eq!(lookup.header.flags & NLM_F_DUMP, 0);
    }

    #[test]
    fn master_replaces_existing_filter() {
        let mut message = LinkMessage::default();
        set_controller(&mut message, 1);
        set_controller(&mut message, 2);

        assert_eq!(message.attributes, vec![LinkAttribute::Controller(2)]);
    }

    #[test]
    fn kind_replaces_existing_filter() {
        let mut message = LinkMessage::default();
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
        let mut message = LinkMessage::default();
        set_ext_mask(&mut message, LinkExtMask::BrVlan);
        set_ext_mask(&mut message, LinkExtMask::BrVlanCompressed);

        assert_eq!(
            message.attributes,
            vec![LinkAttribute::ExtMask(LinkExtMask::BrVlanCompressed)]
        );
    }

    #[test]
    fn lookup_removes_dump_only_filters_from_request() {
        let mut message = LinkMessage::default();
        message.attributes.push(LinkAttribute::Controller(3));
        message
            .attributes
            .push(LinkAttribute::LinkInfo(vec![LinkInfo::Kind(
                InfoKind::Dummy,
            )]));
        message
            .attributes
            .push(LinkAttribute::ExtMask(LinkExtMask::Vf));

        remove_dump_only_filters(&mut message);

        assert_eq!(
            message.attributes,
            vec![LinkAttribute::ExtMask(LinkExtMask::Vf)]
        );
    }

    #[test]
    fn lookup_filter_matches_name_index_master_and_kind() {
        let mut request = LinkMessage::default();
        request.header.index = 7;
        request
            .attributes
            .push(LinkAttribute::IfName("eth0".to_string()));
        request.attributes.push(LinkAttribute::Controller(3));
        request
            .attributes
            .push(LinkAttribute::LinkInfo(vec![LinkInfo::Kind(
                InfoKind::Dummy,
            )]));
        let filter = LinkLookupFilter::from_message(&request);

        let mut message = LinkMessage::default();
        message.header.index = 7;
        message
            .attributes
            .push(LinkAttribute::IfName("eth0".to_string()));
        message.attributes.push(LinkAttribute::Controller(3));
        message
            .attributes
            .push(LinkAttribute::LinkInfo(vec![LinkInfo::Kind(
                InfoKind::Dummy,
            )]));
        assert!(filter.matches(&message));

        message.header.index = 8;
        assert!(!filter.matches(&message));
        message.header.index = 7;

        message.attributes.clear();
        message
            .attributes
            .push(LinkAttribute::IfName("eth1".to_string()));
        assert!(!filter.matches(&message));
    }
}
