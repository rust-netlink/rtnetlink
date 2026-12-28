// SPDX-License-Identifier: MIT

use futures_util::{
    future::{self, Either},
    stream::{self, Stream, StreamExt},
    FutureExt, TryStreamExt,
};
use netlink_packet_core::{NetlinkMessage, NLM_F_DUMP, NLM_F_REQUEST};
use netlink_packet_route::{
    route::{
        RouteAttribute, RouteHeader, RouteMessage, RouteProtocol, RouteScope,
        RouteType,
    },
    AddressFamily, RouteNetlinkMessage,
};

use super::{nexthop::NexthopTable, oif::OifMatcher};
use crate::{
    dump_filter::FilterDump, dump_stream::parse_dump_stream, try_rtnl, Error,
    Handle,
};

/// A request to dump routes using `RTM_GETROUTE` with `NLM_F_DUMP`.
///
/// This request exposes only selectors supported by kernel route dumps:
/// address family, table, protocol, route type, and output interface. When
/// strict checking is enabled on the connection, the kernel applies every
/// selector set on this request and [`Self::execute`] performs no userspace
/// post-filtering. Otherwise, [`Self::execute`] applies those selectors in
/// userspace before yielding messages.
///
/// Scope, destination, source, and TOS cannot be used as strict route dump
/// filters. Destination, source, and TOS are intentionally not exposed by
/// this request; filter those fields on the returned [`RouteMessage`] values
/// yourself, preferably before converting them into another type. Scope
/// filtering is available through the userspace-only [`Self::filter_scope`]
/// helper, which is separate from the kernel/userspace `match_*` design and
/// always filters in [`Self::execute`]. With strict checking, do not reapply
/// the selectors already handled by the `match_*` methods; the kernel results
/// are authoritative.
#[derive(Debug, Clone)]
#[must_use]
pub struct RouteDumpRequest {
    handle: Handle,
    message: RouteMessage,
    userspace_scope: Option<RouteScope>,
}

impl RouteDumpRequest {
    pub(crate) fn new(handle: Handle) -> Self {
        RouteDumpRequest {
            handle,
            message: RouteMessage::default(),
            userspace_scope: None,
        }
    }

    /// Select the address family.
    ///
    /// The kernel applies this filter when strict checking is enabled.
    /// Otherwise, [`Self::execute`] filters the returned routes in userspace.
    pub fn match_family(mut self, family: AddressFamily) -> Self {
        self.message.header.address_family = family;
        self
    }

    /// Restrict the dump to the given routing table.
    ///
    /// This sets `RTA_TABLE` and therefore also supports table identifiers
    /// greater than 255. The kernel applies this filter when strict checking
    /// is enabled. Otherwise, [`Self::execute`] filters the returned routes in
    /// userspace.
    pub fn match_table(mut self, table: u32) -> Self {
        set_table(&mut self.message, table);
        self
    }

    /// Restrict the dump to routes with the given protocol.
    ///
    /// The kernel applies this filter when strict checking is enabled.
    /// Otherwise, [`Self::execute`] filters the returned routes in userspace.
    pub fn match_protocol(mut self, protocol: RouteProtocol) -> Self {
        self.message.header.protocol = protocol;
        self
    }

    /// Restrict the dump to routes with the given route type.
    ///
    /// The kernel applies this filter when strict checking is enabled.
    /// Otherwise, [`Self::execute`] filters the returned routes in userspace.
    pub fn match_kind(mut self, kind: RouteType) -> Self {
        self.message.header.kind = kind;
        self
    }

    /// Restrict the dump to routes using the given output interface.
    ///
    /// The kernel applies this filter when strict checking is enabled.
    /// Otherwise, [`Self::execute`] filters the returned routes in userspace.
    /// When a route uses `RTA_NH_ID`, the userspace fallback dumps the kernel
    /// nexthop table and resolves the nexthop object, including nexthop
    /// groups, so the result matches kernel-side filtering.
    pub fn match_oif(mut self, ifindex: u32) -> Self {
        set_oif(&mut self.message, ifindex);
        self
    }

    /// Restrict the returned routes to those with the given scope in
    /// userspace.
    ///
    /// The kernel does not support scope as a route dump filter, so this is a
    /// userspace-only helper and is not part of the kernel/userspace unified
    /// `match_*` filtering design. It does not modify the netlink request
    /// message and is always applied by [`Self::execute`], including when
    /// kernel-side dump filtering is enabled. Calling it again replaces the
    /// previous scope filter.
    pub fn filter_scope(mut self, scope: RouteScope) -> Self {
        self.userspace_scope = Some(scope);
        self
    }

    /// Return a mutable reference to the dump request message.
    pub fn message_mut(&mut self) -> &mut RouteMessage {
        &mut self.message
    }

    /// Execute the dump request.
    ///
    /// When kernel dump filtering is enabled on the handle, the kernel applies
    /// every `match_*` selector set on this request and this performs no
    /// userspace post-filtering for them. Otherwise, those selectors are
    /// applied in userspace. Filters added with [`Self::filter_scope`] are
    /// always applied in userspace.
    ///
    /// If the kernel reports an interrupted or inconsistent dump
    /// (`NLM_F_DUMP_INTR`) or messages are lost (`NLMSG_OVERRUN`), the stream
    /// yields [`Error::IncompleteDump`]. Discard any entries already yielded
    /// and retry the dump.
    pub fn execute(
        self,
    ) -> impl Stream<Item = Result<RouteMessage, Error>> + Send {
        let RouteDumpRequest {
            handle,
            message,
            userspace_scope,
        } = self;

        let mut filter = if handle.has_kernel_dump_filter() {
            None
        } else {
            RouteDumpFilter::from_message(&message)
        };
        if let Some(scope) = userspace_scope {
            filter.get_or_insert_with(RouteDumpFilter::default).scope =
                Some(scope);
        }

        if filter.as_ref().is_some_and(|filter| filter.oif.is_some()) {
            let filter = filter.take().expect("checked above");
            let request = async move {
                let mut filter = filter;
                let mut matcher =
                    OifMatcher::new(filter.oif.expect("checked above"));
                matcher.resolve_l3mdev(&handle).await?;
                filter.oif_matcher = Some(matcher);
                filter.nexthops = Some(NexthopTable::dump(&handle).await?);
                Ok::<_, Error>(request_and_filter(
                    handle,
                    message,
                    Some(filter),
                ))
            };
            Either::Left(stream::once(Box::pin(request)).try_flatten())
        } else {
            Either::Right(request_and_filter(handle, message, filter))
        }
    }
}

fn request_and_filter(
    handle: Handle,
    message: RouteMessage,
    filter: Option<RouteDumpFilter>,
) -> impl Stream<Item = Result<RouteMessage, Error>> + Send {
    let req = request(message);

    match handle.request(req) {
        Ok(response) => {
            let response = parse_dump_stream(response).map(|msg| {
                Ok::<RouteMessage, Error>(try_rtnl!(
                    msg,
                    RouteNetlinkMessage::NewRoute
                ))
            });
            Either::Left(match filter {
                Some(filter) => Either::Left(FilterDump::new(
                    response,
                    move |message: &RouteMessage| filter.matches(message),
                )),
                None => Either::Right(response),
            })
        }
        Err(e) => {
            Either::Right(future::err::<RouteMessage, Error>(e).into_stream())
        }
    }
}

fn request(message: RouteMessage) -> NetlinkMessage<RouteNetlinkMessage> {
    let mut req = NetlinkMessage::from(RouteNetlinkMessage::GetRoute(message));
    req.header.flags = NLM_F_REQUEST | NLM_F_DUMP;
    req
}

#[derive(Debug, Clone, Default)]
struct RouteDumpFilter {
    family: Option<AddressFamily>,
    table: Option<u32>,
    protocol: Option<RouteProtocol>,
    kind: Option<RouteType>,
    oif: Option<u32>,
    oif_matcher: Option<OifMatcher>,
    nexthops: Option<NexthopTable>,
    scope: Option<RouteScope>,
}

impl RouteDumpFilter {
    fn from_message(message: &RouteMessage) -> Option<Self> {
        let family = (message.header.address_family != AddressFamily::Unspec)
            .then_some(message.header.address_family);
        let table = route_table(message);
        let protocol = (message.header.protocol != RouteProtocol::Unspec)
            .then_some(message.header.protocol);
        let kind = (message.header.kind != RouteType::Unspec)
            .then_some(message.header.kind);
        let oif =
            message.attributes.iter().rev().find_map(
                |attribute| match attribute {
                    RouteAttribute::Oif(ifindex) => Some(*ifindex),
                    _ => None,
                },
            );

        (family.is_some()
            || table.is_some()
            || protocol.is_some()
            || kind.is_some()
            || oif.is_some())
        .then_some(Self {
            family,
            table,
            protocol,
            kind,
            oif,
            oif_matcher: None,
            nexthops: None,
            scope: None,
        })
    }

    fn matches(&self, message: &RouteMessage) -> Result<bool, Error> {
        if let Some(family) = self.family {
            if message.header.address_family != family {
                return Ok(false);
            }
        }

        if let Some(scope) = self.scope {
            if message.header.scope != scope {
                return Ok(false);
            }
        }

        if let Some(table) = self.table {
            if route_table(message) != Some(table) {
                return Ok(false);
            }
        }

        if let Some(protocol) = self.protocol {
            if message.header.protocol != protocol {
                return Ok(false);
            }
        }

        if let Some(kind) = self.kind {
            if message.header.kind != kind {
                return Ok(false);
            }
        }

        if self.oif.is_some() {
            let matcher = self.oif_matcher.as_ref().ok_or_else(|| {
                Error::UnsupportedDumpFilter(
                    "output interface matcher was not initialized".to_string(),
                )
            })?;
            return route_matches_oif(message, matcher, self.nexthops.as_ref());
        }

        Ok(true)
    }
}

fn route_table(message: &RouteMessage) -> Option<u32> {
    message
        .attributes
        .iter()
        .rev()
        .find_map(|attribute| match attribute {
            RouteAttribute::Table(table) => Some(*table),
            _ => None,
        })
        .filter(|table| *table != 0)
        .or_else(|| {
            (message.header.table != RouteHeader::RT_TABLE_UNSPEC)
                .then_some(u32::from(message.header.table))
        })
}

fn route_matches_oif(
    message: &RouteMessage,
    matcher: &OifMatcher,
    nexthops: Option<&NexthopTable>,
) -> Result<bool, Error> {
    let mut visible_matched = false;
    let mut nh_ids = Vec::new();

    for attribute in &message.attributes {
        match attribute {
            RouteAttribute::Oif(actual) => {
                visible_matched |= matcher.matches(*actual);
            }
            RouteAttribute::MultiPath(next_hops) => {
                for next_hop in next_hops {
                    visible_matched |=
                        matcher.matches(next_hop.interface_index);
                }
            }
            RouteAttribute::NhId(id) => nh_ids.push(*id),
            _ => {}
        }
    }

    if nh_ids.is_empty() {
        return Ok(visible_matched);
    }

    let nexthops = nexthops.ok_or_else(|| {
        Error::UnsupportedDumpFilter(
            "cannot resolve RTA_NH_ID because the nexthop table was not dumped"
                .to_string(),
        )
    })?;

    for id in nh_ids {
        if nexthops.uses_dev(id, matcher)? {
            return Ok(true);
        }
    }

    Ok(false)
}

fn set_table(message: &mut RouteMessage, table: u32) {
    message
        .attributes
        .retain(|attribute| !matches!(attribute, RouteAttribute::Table(_)));
    message.attributes.push(RouteAttribute::Table(table));
}

fn set_oif(message: &mut RouteMessage, ifindex: u32) {
    message
        .attributes
        .retain(|attribute| !matches!(attribute, RouteAttribute::Oif(_)));
    message.attributes.push(RouteAttribute::Oif(ifindex));
}

#[cfg(test)]
mod tests {
    use netlink_packet_core::NLM_F_DUMP;
    use netlink_packet_route::route::{
        RouteAttribute, RouteNextHop, RouteProtocol, RouteType,
    };

    use super::*;

    #[test]
    fn dump_sets_dump_flag() {
        let request = request(RouteMessage::default());
        assert_ne!(request.header.flags & NLM_F_DUMP, 0);
    }

    #[test]
    fn table_replaces_existing_filter() {
        let mut message = RouteMessage::default();
        set_table(&mut message, 1);
        set_table(&mut message, 2);

        assert_eq!(message.attributes, vec![RouteAttribute::Table(2)]);
    }

    #[test]
    fn oif_replaces_existing_filter() {
        let mut message = RouteMessage::default();
        set_oif(&mut message, 1);
        set_oif(&mut message, 2);

        assert_eq!(message.attributes, vec![RouteAttribute::Oif(2)]);
    }

    #[test]
    fn header_filters_are_recorded() {
        let mut message = RouteMessage::default();
        message.header.protocol = RouteProtocol::Static;
        message.header.kind = RouteType::Unicast;

        assert_eq!(message.header.protocol, RouteProtocol::Static);
        assert_eq!(message.header.kind, RouteType::Unicast);
    }

    #[test]
    fn default_message_does_not_create_userspace_filter() {
        assert!(
            RouteDumpFilter::from_message(&RouteMessage::default()).is_none()
        );
    }

    #[test]
    fn route_filter_matches_header_and_table_fields() {
        let mut request = RouteMessage::default();
        request.header.address_family = AddressFamily::Inet;
        request.header.protocol = RouteProtocol::Static;
        request.header.kind = RouteType::Unicast;
        set_table(&mut request, 254);
        let filter = RouteDumpFilter::from_message(&request).unwrap();

        let mut matching = RouteMessage::default();
        matching.header.address_family = AddressFamily::Inet;
        matching.header.protocol = RouteProtocol::Static;
        matching.header.kind = RouteType::Unicast;
        matching.attributes.push(RouteAttribute::Table(254));
        assert!(filter.matches(&matching).unwrap());

        matching.attributes = vec![RouteAttribute::Table(255)];
        assert!(!filter.matches(&matching).unwrap());
    }

    #[test]
    fn route_filter_matches_userspace_scope() {
        let filter = RouteDumpFilter {
            scope: Some(RouteScope::Link),
            ..Default::default()
        };

        let mut matching = RouteMessage::default();
        matching.header.scope = RouteScope::Link;
        assert!(filter.matches(&matching).unwrap());

        matching.header.scope = RouteScope::Universe;
        assert!(!filter.matches(&matching).unwrap());
    }

    #[test]
    fn route_filter_matches_direct_and_multipath_oif() {
        let mut request = RouteMessage::default();
        set_oif(&mut request, 7);
        let mut filter = RouteDumpFilter::from_message(&request).unwrap();
        filter.oif_matcher = Some(OifMatcher::new(7));

        let mut direct = RouteMessage::default();
        direct.attributes.push(RouteAttribute::Oif(7));
        assert!(filter.matches(&direct).unwrap());

        let mut multipath = RouteMessage::default();
        let mut next_hop = RouteNextHop::default();
        next_hop.interface_index = 7;
        multipath
            .attributes
            .push(RouteAttribute::MultiPath(vec![next_hop]));
        assert!(filter.matches(&multipath).unwrap());

        let mut other_interface = RouteMessage::default();
        other_interface.attributes.push(RouteAttribute::Oif(8));
        assert!(!filter.matches(&other_interface).unwrap());
    }

    #[test]
    fn route_filter_resolves_nexthop_id() {
        let mut request = RouteMessage::default();
        set_oif(&mut request, 7);
        let mut filter = RouteDumpFilter::from_message(&request).unwrap();
        filter.oif_matcher = Some(OifMatcher::new(7));
        let mut nexthops = NexthopTable::default();
        nexthops.entries.insert(
            42,
            super::super::nexthop::NexthopEntry::Single { oif: Some(7) },
        );
        filter.nexthops = Some(nexthops);

        let mut message = RouteMessage::default();
        message.attributes.push(RouteAttribute::NhId(42));
        assert!(filter.matches(&message).unwrap());

        let mut request = RouteMessage::default();
        set_oif(&mut request, 8);
        let mut other_filter = RouteDumpFilter::from_message(&request).unwrap();
        other_filter.oif_matcher = Some(OifMatcher::new(8));
        other_filter.nexthops = filter.nexthops.clone();
        assert!(!other_filter.matches(&message).unwrap());
    }
}
