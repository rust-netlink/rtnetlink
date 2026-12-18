// SPDX-License-Identifier: MIT

use std::{
    collections::{HashMap, HashSet},
    io::ErrorKind,
};

use futures_util::stream::StreamExt;
use netlink_packet_core::{
    parse_u32, NetlinkMessage, NetlinkPayload, NlaBuffer, NlasIterator,
    NLM_F_DUMP, NLM_F_REQUEST,
};
use netlink_packet_route::{DefaultMessage, RouteNetlinkMessage};

use super::oif::OifMatcher;
use crate::{Error, Handle};

const RTM_NEWNEXTHOP: u16 = 104;
const RTM_GETNEXTHOP: u16 = 106;

const NHMSG_SIZE: usize = 8;
const NEXTHOP_GRP_SIZE: usize = 8;

const NHA_ID: u16 = 1;
const NHA_GROUP: u16 = 2;
const NHA_OIF: u16 = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NexthopEntry {
    Single { oif: Option<u32> },
    Group(Vec<u32>),
}

/// A userspace snapshot of the kernel nexthop table.
#[derive(Debug, Clone, Default)]
pub(crate) struct NexthopTable {
    pub(crate) entries: HashMap<u32, NexthopEntry>,
}

impl NexthopTable {
    pub(crate) async fn dump(handle: &mut Handle) -> Result<Self, Error> {
        // `netlink-packet-route` does not model nexthop messages yet, so the
        // dump is sent and parsed as an opaque route-netlink message.
        let mut response = handle.request(request())?;
        let mut table = Self::default();

        while let Some(message) = response.next().await {
            let message = match message {
                Ok(message) => message,
                Err(Error::NetlinkError(err))
                    if err.to_io().kind() == ErrorKind::Unsupported =>
                {
                    return Ok(Self::default());
                }
                Err(err) => return Err(err),
            };
            let (header, payload) = message.into_parts();
            match payload {
                NetlinkPayload::InnerMessage(RouteNetlinkMessage::Other(
                    message,
                )) if message.message_type() == RTM_NEWNEXTHOP => {
                    let (id, entry) = parse_nexthop(message)?;
                    table.entries.insert(id, entry);
                }
                NetlinkPayload::Error(err)
                    if err.to_io().kind() == ErrorKind::Unsupported =>
                {
                    return Ok(Self::default());
                }
                NetlinkPayload::Error(err) => {
                    return Err(Error::NetlinkError(err));
                }
                payload => {
                    return Err(Error::UnexpectedMessage(NetlinkMessage::new(
                        header, payload,
                    )));
                }
            }
        }

        Ok(table)
    }

    /// Return whether the nexthop object uses an interface matched by
    /// `matcher`.
    ///
    /// Nexthop groups are traversed recursively, matching the kernel's
    /// `nexthop_uses_dev()` behavior.
    pub(crate) fn uses_dev(
        &self,
        id: u32,
        matcher: &OifMatcher,
    ) -> Result<bool, Error> {
        self.uses_dev_inner(id, matcher, &mut HashSet::new())
    }

    fn uses_dev_inner(
        &self,
        id: u32,
        matcher: &OifMatcher,
        visiting: &mut HashSet<u32>,
    ) -> Result<bool, Error> {
        if !visiting.insert(id) {
            return Err(Error::InvalidNexthopData(format!(
                "group cycle involving ID {id}"
            )));
        }

        let result = match self.entries.get(&id) {
            Some(NexthopEntry::Single { oif: Some(oif) }) => {
                Ok(matcher.matches(*oif))
            }
            Some(NexthopEntry::Single { oif: None }) => Ok(false),
            Some(NexthopEntry::Group(members)) => {
                let mut matched = false;
                for member in members {
                    if self.uses_dev_inner(*member, matcher, visiting)? {
                        matched = true;
                        break;
                    }
                }
                Ok(matched)
            }
            None => Err(Error::UnsupportedDumpFilter(format!(
                "nexthop ID {id} is missing from the nexthop dump"
            ))),
        };

        visiting.remove(&id);
        result
    }
}

fn request() -> NetlinkMessage<RouteNetlinkMessage> {
    let mut request = NetlinkMessage::from(RouteNetlinkMessage::Other(
        DefaultMessage::new(RTM_GETNEXTHOP, vec![0; NHMSG_SIZE]),
    ));
    request.header.flags = NLM_F_REQUEST | NLM_F_DUMP;
    request
}

fn parse_nexthop(
    message: DefaultMessage,
) -> Result<(u32, NexthopEntry), Error> {
    let payload = message.payload();
    if payload.len() < NHMSG_SIZE {
        return Err(Error::InvalidNexthopData(format!(
            "message is shorter than {} bytes",
            NHMSG_SIZE
        )));
    }

    let mut id = None;
    let mut oif = None;
    let mut group = None;

    let nlas = NlasIterator::new(&payload[NHMSG_SIZE..]).map_err(|err| {
        Error::InvalidNexthopData(format!("invalid attributes: {err}"))
    })?;
    for nla in nlas {
        match nla.kind_bare() {
            NHA_ID => {
                id = Some(parse_nla_u32(&nla, "NHA_ID")?);
            }
            NHA_GROUP => {
                group = Some(parse_group(&nla)?);
            }
            NHA_OIF => {
                oif = Some(parse_nla_u32(&nla, "NHA_OIF")?);
            }
            _ => {}
        }
    }

    let id = id.ok_or_else(|| {
        Error::InvalidNexthopData("message has no NHA_ID".to_string())
    })?;
    let entry = match group {
        Some(members) => NexthopEntry::Group(members),
        None => NexthopEntry::Single { oif },
    };
    Ok((id, entry))
}

fn parse_group(nla: &NlaBuffer<'_>) -> Result<Vec<u32>, Error> {
    let value = nla.value();
    if value.len() % NEXTHOP_GRP_SIZE != 0 {
        return Err(Error::InvalidNexthopData(format!(
            "NHA_GROUP length {} is not a multiple of {}",
            value.len(),
            NEXTHOP_GRP_SIZE
        )));
    }

    value
        .chunks_exact(NEXTHOP_GRP_SIZE)
        .map(|entry| {
            parse_u32(&entry[..4]).map_err(|err| {
                Error::InvalidNexthopData(format!(
                    "invalid NHA_GROUP entry: {err}"
                ))
            })
        })
        .collect()
}

fn parse_nla_u32(nla: &NlaBuffer<'_>, name: &str) -> Result<u32, Error> {
    parse_u32(nla.value()).map_err(|err| {
        Error::InvalidNexthopData(format!("invalid {name}: {err}"))
    })
}

#[cfg(test)]
mod tests {
    use netlink_packet_core::{Nla, NLA_F_NET_BYTEORDER};

    use super::*;

    struct TestNla {
        kind: u16,
        value: Vec<u8>,
    }

    impl Nla for TestNla {
        fn emit_value(
            &self,
            out: &mut netlink_packet_core::EmitWriter<'_>,
        ) -> Result<(), netlink_packet_core::EncodeError> {
            out.extend_from_slice(&self.value);
            Ok(())
        }

        fn kind(&self) -> u16 {
            self.kind
        }
    }

    fn nla(kind: u16, value: impl AsRef<[u8]>) -> Vec<u8> {
        let mut buffer = Vec::new();
        TestNla {
            kind,
            value: value.as_ref().to_vec(),
        }
        .emit(&mut buffer)
        .unwrap();
        buffer
    }

    fn message(nlas: &[Vec<u8>]) -> DefaultMessage {
        let mut payload = vec![0; NHMSG_SIZE];
        for nla in nlas {
            payload.extend_from_slice(nla);
        }
        DefaultMessage::new(RTM_NEWNEXTHOP, payload)
    }

    #[test]
    fn parses_single_nexthop() {
        let message = message(&[
            nla(NHA_ID, 42u32.to_ne_bytes()),
            nla(NHA_OIF, 7u32.to_ne_bytes()),
        ]);
        assert_eq!(
            parse_nexthop(message).unwrap(),
            (42, NexthopEntry::Single { oif: Some(7) })
        );
    }

    #[test]
    fn ignores_attribute_flag_bits() {
        let message = message(&[
            nla(NHA_ID | NLA_F_NET_BYTEORDER, 42u32.to_ne_bytes()),
            nla(NHA_OIF | NLA_F_NET_BYTEORDER, 7u32.to_ne_bytes()),
        ]);
        assert_eq!(
            parse_nexthop(message).unwrap(),
            (42, NexthopEntry::Single { oif: Some(7) })
        );
    }

    #[test]
    fn parses_nexthop_group() {
        let mut group = Vec::new();
        group.extend_from_slice(&1u32.to_ne_bytes());
        group.extend_from_slice(&[1, 0, 0, 0]);
        group.extend_from_slice(&2u32.to_ne_bytes());
        group.extend_from_slice(&[1, 0, 0, 0]);

        let message =
            message(&[nla(NHA_ID, 42u32.to_ne_bytes()), nla(NHA_GROUP, group)]);
        assert_eq!(
            parse_nexthop(message).unwrap(),
            (42, NexthopEntry::Group(vec![1, 2]))
        );
    }

    #[test]
    fn resolves_group_members_recursively() {
        let mut table = NexthopTable::default();
        table.entries.insert(42, NexthopEntry::Group(vec![1, 2]));
        table
            .entries
            .insert(1, NexthopEntry::Single { oif: Some(7) });
        table
            .entries
            .insert(2, NexthopEntry::Single { oif: Some(8) });

        let matcher = OifMatcher::new(8);
        assert!(table.uses_dev(42, &matcher).unwrap());
        let matcher = OifMatcher::new(9);
        assert!(!table.uses_dev(42, &matcher).unwrap());
    }

    #[test]
    fn rejects_group_cycles() {
        let mut table = NexthopTable::default();
        table.entries.insert(42, NexthopEntry::Group(vec![43]));
        table.entries.insert(43, NexthopEntry::Group(vec![42]));

        let matcher = OifMatcher::new(1);
        assert!(matches!(
            table.uses_dev(42, &matcher),
            Err(Error::InvalidNexthopData(_))
        ));
    }
}
