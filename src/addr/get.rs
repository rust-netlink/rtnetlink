// SPDX-License-Identifier: MIT

use std::net::IpAddr;

use futures_util::{
    future::{self, Either},
    stream::{Stream, StreamExt, TryStreamExt},
    FutureExt,
};
use netlink_packet_core::{NetlinkMessage, NLM_F_DUMP, NLM_F_REQUEST};
use netlink_packet_route::{
    address::{AddressAttribute, AddressMessage},
    AddressFamily, RouteNetlinkMessage,
};

use crate::{try_rtnl, Error, Handle};

const PREFIX_LENGTH_FILTER_UNSET: u8 = u8::MAX;
const PREFIX_LENGTH_FILTER_IMPOSSIBLE: u8 = u8::MAX - 1;

#[derive(Debug, Clone)]
#[must_use]
pub struct AddressGetRequest {
    handle: Handle,
    message: AddressMessage,
}

impl AddressGetRequest {
    pub(crate) fn new(handle: Handle) -> Self {
        AddressGetRequest {
            handle,
            message: new_query_message(),
        }
    }

    /// Return a mutable reference to the request message.
    ///
    /// The message is also used to filter the address dump. Changes to its
    /// interface index, prefix length, or address attributes affect the
    /// returned addresses.
    pub fn message_mut(&mut self) -> &mut AddressMessage {
        &mut self.message
    }

    pub fn execute(
        self,
    ) -> impl Stream<Item = Result<AddressMessage, Error>> + Send {
        let AddressGetRequest {
            mut handle,
            message,
        } = self;

        let request_message = request_message(&message);
        let filter = message;
        let mut req = NetlinkMessage::from(RouteNetlinkMessage::GetAddress(
            request_message,
        ));
        req.header.flags = NLM_F_REQUEST | NLM_F_DUMP;

        match handle.request(req) {
            Ok(response) => Either::Left(
                response
                    .map(move |msg| {
                        Ok(try_rtnl!(msg, RouteNetlinkMessage::NewAddress))
                    })
                    .try_filter(move |msg| {
                        future::ready(address_matches(&filter, msg))
                    }),
            ),
            Err(e) => Either::Right(
                future::err::<AddressMessage, Error>(e).into_stream(),
            ),
        }
    }

    /// Return only the addresses of the given interface.
    ///
    /// The interface index is sent with the dump request and also checked
    /// against each returned message.
    pub fn match_ifindex(mut self, ifindex: u32) -> Self {
        self.message.header.index = ifindex;
        self
    }

    /// Return only the addresses with the given prefix length.
    ///
    /// Prefix lengths are filtered in userspace.
    pub fn match_prefix_len(mut self, prefix: u8) -> Self {
        self.message.header.prefix_len = if prefix > 128 {
            PREFIX_LENGTH_FILTER_IMPOSSIBLE
        } else {
            prefix
        };
        self
    }

    /// Return only addresses matching the given address.
    ///
    /// Addresses are filtered in userspace.
    pub fn match_address(mut self, address: IpAddr) -> Self {
        match_address(&mut self.message, address);
        self
    }
}

// RTM_GETADDR dumps do not support address or prefix-length filters in strict
// mode, unlike selective link lookups, so those criteria are applied after the
// dump while the interface index is also sent to the kernel.
//
// See:
// https://lists.infradead.org/pipermail/libnl/2013-June/001014.html
// https://patchwork.ozlabs.org/patch/133440/
fn new_query_message() -> AddressMessage {
    let mut message = AddressMessage::default();
    message.header.prefix_len = PREFIX_LENGTH_FILTER_UNSET;
    message
}

fn match_address(message: &mut AddressMessage, address: IpAddr) {
    message.header.family = match address {
        IpAddr::V4(_) => AddressFamily::Inet,
        IpAddr::V6(_) => AddressFamily::Inet6,
    };
    message.attributes.retain(|attribute| {
        !matches!(
            attribute,
            AddressAttribute::Address(_)
                | AddressAttribute::Local(_)
                | AddressAttribute::Multicast(_)
                | AddressAttribute::Anycast(_)
        )
    });
    message.attributes.push(AddressAttribute::Address(address));
}

fn address_matches(filter: &AddressMessage, message: &AddressMessage) -> bool {
    if filter.header.index != 0 && message.header.index != filter.header.index {
        return false;
    }

    if filter.header.prefix_len != PREFIX_LENGTH_FILTER_UNSET
        && message.header.prefix_len != filter.header.prefix_len
    {
        return false;
    }

    let mut addresses = message_addresses(filter).peekable();
    if addresses.peek().is_none() {
        return true;
    }

    let message_addresses = message_addresses(message).collect::<Vec<_>>();
    addresses.any(|address| message_addresses.contains(&address))
}

fn request_message(filter: &AddressMessage) -> AddressMessage {
    let mut message = filter.clone();
    // These fields are retained in the query for userspace filtering but are
    // rejected by the kernel's strict RTM_GETADDR dump validation.
    message.header.prefix_len = 0;
    message.attributes.retain(|attribute| {
        !matches!(
            attribute,
            AddressAttribute::Address(_)
                | AddressAttribute::Local(_)
                | AddressAttribute::Multicast(_)
                | AddressAttribute::Anycast(_)
        )
    });
    message
}

fn message_addresses(
    message: &AddressMessage,
) -> impl Iterator<Item = IpAddr> + '_ {
    message
        .attributes
        .iter()
        .filter_map(|attribute| match attribute {
            AddressAttribute::Address(address)
            | AddressAttribute::Local(address) => Some(*address),
            AddressAttribute::Multicast(address)
            | AddressAttribute::Anycast(address) => Some(IpAddr::V6(*address)),
            _ => None,
        })
}

#[cfg(test)]
mod tests {
    use std::net::{Ipv4Addr, Ipv6Addr};

    use netlink_packet_route::AddressFamily;

    use super::*;

    fn message(
        index: u32,
        prefix_len: u8,
        attributes: Vec<AddressAttribute>,
    ) -> AddressMessage {
        let mut message = AddressMessage::default();
        message.header.index = index;
        message.header.prefix_len = prefix_len;
        message.attributes = attributes;
        message
    }

    #[test]
    fn empty_query_matches_every_address() {
        let filter = new_query_message();
        let message = message(
            2,
            24,
            vec![AddressAttribute::Address(Ipv4Addr::LOCALHOST.into())],
        );

        assert!(address_matches(&filter, &message));
    }

    #[test]
    fn query_fields_filter_the_dump() {
        let address = Ipv4Addr::new(192, 0, 2, 1);
        let filter =
            message(2, 24, vec![AddressAttribute::Address(address.into())]);
        let matching =
            message(2, 24, vec![AddressAttribute::Local(address.into())]);

        assert!(address_matches(&filter, &matching));
        assert!(!address_matches(
            &filter,
            &message(3, 24, matching.attributes.clone())
        ));
        assert!(!address_matches(
            &filter,
            &message(2, 25, matching.attributes.clone())
        ));
        assert!(!address_matches(
            &filter,
            &message(
                2,
                24,
                vec![AddressAttribute::Address(
                    Ipv4Addr::new(192, 0, 2, 2).into(),
                )],
            ),
        ));
    }

    #[test]
    fn zero_index_disables_index_filtering() {
        let filter = new_query_message();
        let message = message(2, 24, Vec::new());

        assert!(address_matches(&filter, &message));
    }

    #[test]
    fn zero_prefix_length_is_an_explicit_filter() {
        let mut filter = new_query_message();
        filter.header.prefix_len = 0;

        assert!(address_matches(&filter, &message(2, 0, Vec::new())));
        assert!(!address_matches(&filter, &message(2, 24, Vec::new())));
    }

    #[test]
    fn ipv6_multicast_and_anycast_are_matched() {
        let address = Ipv6Addr::LOCALHOST;
        let filter =
            message(2, 128, vec![AddressAttribute::Address(address.into())]);

        assert!(address_matches(
            &filter,
            &message(2, 128, vec![AddressAttribute::Anycast(address)])
        ));
        assert!(address_matches(
            &filter,
            &message(2, 128, vec![AddressAttribute::Multicast(address)])
        ));
    }

    #[test]
    fn address_filter_replaces_the_previous_criterion() {
        let first = Ipv4Addr::new(192, 0, 2, 1);
        let second = Ipv6Addr::LOCALHOST;
        let mut message = new_query_message();
        message
            .attributes
            .push(AddressAttribute::Local(first.into()));

        match_address(&mut message, first.into());
        match_address(&mut message, second.into());

        assert_eq!(message.header.family, AddressFamily::Inet6);
        assert_eq!(
            message.attributes,
            vec![AddressAttribute::Address(second.into())]
        );
    }

    #[test]
    fn request_message_omits_userspace_filters() {
        let filter = message(
            2,
            24,
            vec![
                AddressAttribute::Address(Ipv4Addr::LOCALHOST.into()),
                AddressAttribute::TargetNetNsId(3),
            ],
        );

        let request = request_message(&filter);

        assert_eq!(request.header.index, 2);
        assert_eq!(request.header.prefix_len, 0);
        assert_eq!(
            request.attributes,
            vec![AddressAttribute::TargetNetNsId(3)]
        );
    }
}
