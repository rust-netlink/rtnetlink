// SPDX-License-Identifier: MIT

use std::fmt;

use netlink_packet_core::{ErrorMessage, NetlinkMessage};
use netlink_packet_route::RouteNetlinkMessage;
use netlink_proto::NetlinkProtoError;

#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    UnexpectedMessage(NetlinkMessage<RouteNetlinkMessage>),

    NetlinkError(ErrorMessage),

    NetlinkProtoError(NetlinkProtoError),

    RequestFailed,

    NamespaceError(String),

    NamespaceIoError(String),

    NamespaceThreadError(String),

    InvalidHardwareAddress(Vec<u8>),

    InvalidIp(Vec<u8>),

    InvalidAddress(Vec<u8>, Vec<u8>),

    InvalidNla(String),

    InvalidNsid(u32),

    InvalidRouteLookup(String),

    UnsupportedDumpFilter(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedMessage(msg) => {
                write!(f, "Received an unexpected message {msg:?}")
            }
            Self::NetlinkError(err) => {
                write!(f, "Received a netlink error message {err}")
            }
            Self::NetlinkProtoError(err) => {
                write!(f, "Netlink protocol error: {err}")
            }
            Self::RequestFailed => write!(f, "A netlink request failed"),
            Self::NamespaceError(err) => {
                write!(f, "Namespace error: {err}")
            }
            Self::NamespaceIoError(err) => {
                write!(f, "Namespace I/O error: {err}")
            }
            Self::NamespaceThreadError(err) => {
                write!(f, "Namespace thread error: {err}")
            }
            Self::InvalidHardwareAddress(addr) => write!(
                f,
                "Received a link message (RTM_GETLINK, RTM_NEWLINK, \
                 RTM_SETLINK or RTM_DELLINK) with an invalid hardware address \
                 attribute: {addr:?}."
            ),
            Self::InvalidIp(addr) => {
                write!(f, "Failed to parse an IP address: {addr:?}")
            }
            Self::InvalidAddress(ip, mask) => write!(
                f,
                "Failed to parse a network address (IP and mask): {ip:?}/{mask:?}"
            ),
            Self::InvalidNla(nla) => {
                write!(f, "Attempting to set an invalid NLA: {nla}")
            }
            Self::InvalidNsid(nsid) => {
                write!(
                    f,
                    "Invalid network namespace ID {nsid}: maximum is {}",
                    i32::MAX
                )
            }
            Self::InvalidRouteLookup(err) => {
                write!(f, "Invalid route lookup: {err}")
            }
            Self::UnsupportedDumpFilter(err) => {
                write!(f, "Cannot apply dump filter in userspace: {err}")
            }
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::NetlinkProtoError(err) => Some(err),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn display_names_invalid_link_messages_correctly() {
        assert_eq!(
            Error::InvalidHardwareAddress(vec![1]).to_string(),
            "Received a link message (RTM_GETLINK, RTM_NEWLINK, RTM_SETLINK \
             or RTM_DELLINK) with an invalid hardware address attribute: [1]."
        );
    }

    #[test]
    fn display_names_invalid_nla_correctly() {
        assert_eq!(
            Error::InvalidNla("bad attribute".to_string()).to_string(),
            "Attempting to set an invalid NLA: bad attribute"
        );
    }

    #[test]
    fn display_names_namespace_errors_correctly() {
        assert_eq!(
            Error::NamespaceError(
                "invalid namespace name \"../test\"".to_string()
            )
            .to_string(),
            "Namespace error: invalid namespace name \"../test\""
        );
        assert_eq!(
            Error::NamespaceIoError(
                "failed to create /run/netns/test: EEXIST".to_string()
            )
            .to_string(),
            "Namespace I/O error: failed to create /run/netns/test: EEXIST"
        );
        assert_eq!(
            Error::NamespaceThreadError(
                "namespace creation thread panicked".to_string()
            )
            .to_string(),
            "Namespace thread error: namespace creation thread panicked"
        );
    }

    #[test]
    fn display_names_invalid_route_lookups_correctly() {
        assert_eq!(
            Error::InvalidRouteLookup(
                "table must be unset for a route lookup".to_string()
            )
            .to_string(),
            "Invalid route lookup: table must be unset for a route lookup"
        );
    }

    #[test]
    fn display_names_unsupported_dump_filters_correctly() {
        assert_eq!(
            Error::UnsupportedDumpFilter("no visible nexthop".to_string())
                .to_string(),
            "Cannot apply dump filter in userspace: no visible nexthop"
        );
    }
}
