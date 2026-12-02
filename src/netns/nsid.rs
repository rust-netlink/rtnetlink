// SPDX-License-Identifier: MIT

use std::os::fd::AsRawFd;

use futures_util::StreamExt;
use netlink_packet_core::{
    NetlinkPayload, NLM_F_ACK, NLM_F_ECHO, NLM_F_REQUEST,
};
use netlink_packet_route::{
    nsid::{NsidAttribute, NsidHeader, NsidMessage},
    RouteNetlinkMessage,
};

use super::named::open_named_netns;
use crate::{Error, Handle};

const ASSIGN_NSID_FLAGS: u16 = NLM_F_REQUEST | NLM_F_ACK | NLM_F_ECHO;

/// How the kernel should choose an nsid for a network namespace.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
#[non_exhaustive]
pub enum NsidAssignment {
    /// Let the kernel choose an unused nsid.
    Auto,
    /// Request a specific nsid.
    Explicit(u32),
}

impl NsidAssignment {
    fn requested_nsid(self) -> Result<i32, Error> {
        match self {
            Self::Auto => Ok(-1),
            Self::Explicit(nsid) => {
                i32::try_from(nsid).map_err(|_| Error::InvalidNsid(nsid))
            }
        }
    }
}

/// Handle for network namespace rtnetlink requests.
#[derive(Debug, Clone)]
pub struct NetnsHandle(Handle);

impl NetnsHandle {
    pub(crate) fn new(handle: Handle) -> Self {
        Self(handle)
    }

    /// Resolve a named network namespace to its nsid.
    ///
    /// Equivalent to `RTM_GETNSID`.
    pub fn get_netns_id(&self, name: impl Into<String>) -> NetnsGetNsidRequest {
        NetnsGetNsidRequest::new(self.0.clone(), name.into())
    }

    /// Assign an nsid to a named network namespace.
    ///
    /// Equivalent to `ip netns set NAME auto` or
    /// `ip netns set NAME NETNSID`.
    pub fn assign_netns_id(
        &self,
        name: impl Into<String>,
        assignment: NsidAssignment,
    ) -> NetnsAssignNsidRequest {
        NetnsAssignNsidRequest::new(self.0.clone(), name.into(), assignment)
    }
}

/// Request to resolve a network namespace name to its nsid.
///
/// Equivalent to iproute2's `netns_id_from_name()`.
#[derive(Debug, Clone)]
#[must_use]
pub struct NetnsGetNsidRequest {
    handle: Handle,
    name: String,
}

impl NetnsGetNsidRequest {
    fn new(handle: Handle, name: String) -> Self {
        Self { handle, name }
    }

    /// Execute the request.
    ///
    /// Returns `Some(nsid)` if the namespace has an nsid assigned, or `None`
    /// if it does not (`NETNSA_NSID_NOT_ASSIGNED`).
    pub async fn execute(mut self) -> Result<Option<u32>, Error> {
        let file = open_named_netns(&self.name)?;
        let fd = file.as_raw_fd();

        let mut msg = NsidMessage::default();
        msg.header = NsidHeader::default();
        msg.attributes = vec![NsidAttribute::Fd(fd as u32)];

        let mut req = netlink_packet_core::NetlinkMessage::from(
            RouteNetlinkMessage::GetNsId(msg),
        );
        req.header.flags = NLM_F_REQUEST | NLM_F_ACK;
        let mut resp_stream = self.handle.request(req)?;

        while let Some(resp) = resp_stream.next().await {
            let resp = resp?;
            if let NetlinkPayload::Error(err) = resp.payload {
                return Err(Error::NetlinkError(err));
            }
            if let NetlinkPayload::InnerMessage(RouteNetlinkMessage::NewNsId(
                nsid_msg,
            )) = resp.payload
            {
                if let Some(nsid) = nsid_from_message(nsid_msg) {
                    return Ok(Some(nsid));
                }
            }
        }

        Ok(None)
    }
}

/// Request to assign an nsid to a network namespace.
///
/// Equivalent to iproute2's `set_netns_id_from_name()`.
#[derive(Debug, Clone)]
#[must_use]
pub struct NetnsAssignNsidRequest {
    handle: Handle,
    name: String,
    assignment: NsidAssignment,
    flags: u16,
}

impl NetnsAssignNsidRequest {
    fn new(handle: Handle, name: String, assignment: NsidAssignment) -> Self {
        Self {
            handle,
            name,
            assignment,
            flags: ASSIGN_NSID_FLAGS,
        }
    }

    /// Override the netlink header flags for this request.
    ///
    /// This replaces the default flags.
    pub fn set_flags(self, flags: u16) -> Self {
        let mut ret = self;
        ret.flags = flags;
        ret
    }

    /// Execute the request and return the assigned nsid.
    pub async fn execute(self) -> Result<u32, Error> {
        let Self {
            mut handle,
            name,
            assignment,
            flags,
        } = self;
        let requested_nsid = assignment.requested_nsid()?;
        let file = open_named_netns(&name)?;
        let fd = file.as_raw_fd();

        let mut msg = NsidMessage::default();
        msg.header = NsidHeader::default();
        msg.attributes = vec![
            NsidAttribute::Fd(fd as u32),
            NsidAttribute::Id(requested_nsid),
        ];

        let mut req = netlink_packet_core::NetlinkMessage::from(
            RouteNetlinkMessage::NewNsId(msg),
        );
        req.header.flags = flags;
        let mut resp_stream = handle.request(req)?;

        let mut assigned_nsid = None;
        while let Some(resp) = resp_stream.next().await {
            let resp = resp?;
            if let NetlinkPayload::Error(err) = resp.payload {
                return Err(Error::NetlinkError(err));
            }
            if let NetlinkPayload::InnerMessage(RouteNetlinkMessage::NewNsId(
                nsid_msg,
            )) = resp.payload
            {
                assigned_nsid = nsid_from_message(nsid_msg);
            }
        }

        match (assigned_nsid, assignment) {
            (Some(nsid), _) => Ok(nsid),
            (None, NsidAssignment::Explicit(nsid)) => Ok(nsid),
            (None, NsidAssignment::Auto) => Err(Error::RequestFailed),
        }
    }
}

fn nsid_from_message(msg: NsidMessage) -> Option<u32> {
    msg.attributes.into_iter().find_map(|attr| match attr {
        NsidAttribute::Id(nsid) => u32::try_from(nsid).ok(),
        _ => None,
    })
}
