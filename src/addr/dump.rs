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

use crate::{try_rtnl, Error, Handle};

/// A request to dump addresses using `RTM_GETADDR` with `NLM_F_DUMP`.
///
/// The kernel supports filtering address dumps by address family and interface
/// index. Address, prefix length, scope, and flag matching must be performed by
/// the caller on the returned stream.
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

    /// Select the address family handled by the kernel.
    ///
    /// With [`AddressFamily::Unspec`], the kernel walks all supported protocol
    /// families. Set [`AddressFamily::Inet`] or [`AddressFamily::Inet6`] to
    /// restrict the dump to one family.
    pub fn match_family(mut self, family: AddressFamily) -> Self {
        self.message.header.family = family;
        self
    }

    /// Restrict the dump to addresses on the given interface.
    ///
    /// This sets `ifaddrmsg.ifa_index`. The kernel applies this filter when
    /// `NETLINK_GET_STRICT_CHK` is enabled.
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
    pub fn execute(
        self,
    ) -> impl Stream<Item = Result<AddressMessage, Error>> + Send {
        let AddressDumpRequest {
            mut handle,
            message,
        } = self;

        let req = request(message);

        match handle.request(req) {
            Ok(response) => Either::Left(response.map(move |msg| {
                Ok(try_rtnl!(msg, RouteNetlinkMessage::NewAddress))
            })),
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

#[cfg(test)]
mod tests {
    use netlink_packet_core::NLM_F_DUMP;

    use super::*;

    #[test]
    fn dump_sets_dump_flag() {
        let request = request(AddressMessage::default());
        assert_ne!(request.header.flags & NLM_F_DUMP, 0);
    }
}
