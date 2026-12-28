// SPDX-License-Identifier: MIT

use futures_util::{
    future::{self, Either},
    stream::{Stream, StreamExt},
    FutureExt,
};
use netlink_packet_core::{NetlinkMessage, NLM_F_DUMP, NLM_F_REQUEST};
use netlink_packet_route::{
    address::AddressMessage, AddressFamily, RouteNetlinkMessage,
};

use crate::{
    dump_filter::FilterDump, dump_stream::parse_dump_stream, try_rtnl, Error,
    Handle,
};

/// A request to dump addresses using `RTM_GETADDR` with `NLM_F_DUMP`.
///
/// Address dumps can be filtered by address family and interface index. When
/// strict checking is enabled on the connection, the kernel applies these
/// filters. Otherwise, [`Self::execute`] applies them in userspace before
/// yielding messages. Address, prefix length, scope, and flag matching must be
/// performed by the caller on the returned stream.
#[derive(Debug, Clone)]
#[must_use]
pub struct AddressDumpRequest {
    handle: Handle,
    message: AddressMessage,
}

impl AddressDumpRequest {
    pub(crate) fn new(handle: Handle) -> Self {
        AddressDumpRequest {
            handle,
            message: AddressMessage::default(),
        }
    }

    /// Select the address family.
    ///
    /// With [`AddressFamily::Unspec`], all supported protocol families are
    /// returned. Set [`AddressFamily::Inet`] or [`AddressFamily::Inet6`] to
    /// restrict the dump to one family. The kernel applies this filter when
    /// strict checking is enabled. Otherwise, [`Self::execute`] filters the
    /// returned addresses in userspace.
    pub fn match_family(mut self, family: AddressFamily) -> Self {
        self.message.header.family = family;
        self
    }

    /// Restrict the dump to addresses on the given interface.
    ///
    /// This sets `ifaddrmsg.ifa_index`. The kernel applies this filter when
    /// `NETLINK_GET_STRICT_CHK` is enabled. Otherwise, [`Self::execute`]
    /// filters the returned addresses in userspace.
    pub fn match_ifindex(mut self, ifindex: u32) -> Self {
        self.message.header.index = ifindex;
        self
    }

    /// Return a mutable reference to the dump request message.
    ///
    /// The kernel rejects unsupported attributes and nonzero prefix lengths
    /// when strict checking is enabled.
    pub fn message_mut(&mut self) -> &mut AddressMessage {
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
    ) -> impl Stream<Item = Result<AddressMessage, Error>> + Send {
        let AddressDumpRequest { handle, message } = self;

        let filter = if handle.has_kernel_dump_filter() {
            None
        } else {
            AddressDumpFilter::from_message(&message)
        };
        let req = request(message);

        match handle.request(req) {
            Ok(response) => {
                let response = parse_dump_stream(response).map(|msg| {
                    Ok::<AddressMessage, Error>(try_rtnl!(
                        msg,
                        RouteNetlinkMessage::NewAddress
                    ))
                });
                Either::Left(match filter {
                    Some(filter) => Either::Left(FilterDump::new(
                        response,
                        move |message: &AddressMessage| {
                            Ok::<bool, Error>(filter.matches(message))
                        },
                    )),
                    None => Either::Right(response),
                })
            }
            Err(e) => Either::Right(
                future::err::<AddressMessage, Error>(e).into_stream(),
            ),
        }
    }
}

fn request(message: AddressMessage) -> NetlinkMessage<RouteNetlinkMessage> {
    let mut req =
        NetlinkMessage::from(RouteNetlinkMessage::GetAddress(message));
    req.header.flags = NLM_F_REQUEST | NLM_F_DUMP;
    req
}

#[derive(Debug, Clone)]
struct AddressDumpFilter {
    family: Option<AddressFamily>,
    ifindex: Option<u32>,
}

impl AddressDumpFilter {
    fn from_message(message: &AddressMessage) -> Option<Self> {
        let family = (message.header.family != AddressFamily::Unspec)
            .then_some(message.header.family);
        let ifindex =
            (message.header.index != 0).then_some(message.header.index);

        (family.is_some() || ifindex.is_some())
            .then_some(Self { family, ifindex })
    }

    fn matches(&self, message: &AddressMessage) -> bool {
        if let Some(family) = self.family {
            if message.header.family != family {
                return false;
            }
        }
        if let Some(ifindex) = self.ifindex {
            if message.header.index != ifindex {
                return false;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use netlink_packet_core::NLM_F_DUMP;

    use super::*;

    #[test]
    fn dump_sets_dump_flag() {
        let request = request(AddressMessage::default());
        assert_ne!(request.header.flags & NLM_F_DUMP, 0);
    }

    #[test]
    fn default_message_does_not_create_userspace_filter() {
        assert!(AddressDumpFilter::from_message(&AddressMessage::default())
            .is_none());
    }

    #[test]
    fn address_filter_matches_family_and_ifindex() {
        let mut request = AddressMessage::default();
        request.header.family = AddressFamily::Inet6;
        request.header.index = 4;
        let filter = AddressDumpFilter::from_message(&request).unwrap();

        let mut message = AddressMessage::default();
        message.header.family = AddressFamily::Inet6;
        message.header.index = 4;
        assert!(filter.matches(&message));

        message.header.index = 5;
        assert!(!filter.matches(&message));

        message.header.index = 4;
        message.header.family = AddressFamily::Inet;
        assert!(!filter.matches(&message));
    }
}
