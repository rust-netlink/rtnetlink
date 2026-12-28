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

    /// The netlink dump was incomplete because messages were lost or the
    /// dump was inconsistent; the operation can be retried.
    IncompleteDump,

    RequestFailed,

    NamespaceError(String),

    NamespaceIoError(String),

    NamespaceThreadError(String),

    InvalidNla(String),

    InvalidNexthopData(String),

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
            Self::IncompleteDump => write!(
                f,
                "Netlink dump was incomplete or interrupted; retry the dump"
            ),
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
            Self::InvalidNla(nla) => {
                write!(f, "Invalid netlink attribute: {nla}")
            }
            Self::InvalidNexthopData(err) => {
                write!(f, "Invalid nexthop data: {err}")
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
            Self::NetlinkError(err) => Some(err),
            Self::NetlinkProtoError(err) => Some(err),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use netlink_packet_core::{ErrorMessage, ExtendedAckAttribute};

    use super::Error;

    #[test]
    fn source_exposes_netlink_error() {
        let error =
            Error::NetlinkError(ErrorMessage::new(-22, Vec::new(), Vec::new()));

        assert!(std::error::Error::source(&error).is_some());
    }

    #[test]
    fn display_includes_extended_ack_message() {
        let error = Error::NetlinkError(ErrorMessage::new(
            -22,
            Vec::new(),
            vec![ExtendedAckAttribute::Msg(
                "Invalid prefix length".to_string(),
            )],
        ));

        assert!(error.to_string().ends_with(": Invalid prefix length"));
    }

    #[test]
    fn display_names_invalid_nla_correctly() {
        assert_eq!(
            Error::InvalidNla("bad attribute".to_string()).to_string(),
            "Invalid netlink attribute: bad attribute"
        );
    }

    #[test]
    fn display_names_invalid_nexthop_data_correctly() {
        assert_eq!(
            Error::InvalidNexthopData("message has no NHA_ID".to_string())
                .to_string(),
            "Invalid nexthop data: message has no NHA_ID"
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
    fn display_names_incomplete_dump_correctly() {
        let error = Error::IncompleteDump;
        assert!(error.to_string().contains("retry"));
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
