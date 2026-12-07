// SPDX-License-Identifier: MIT

//! Network namespace lifecycle and NSID operations.

mod lifecycle;
mod named;
mod nsid;

#[cfg(test)]
pub(crate) use self::named::{NETNS_PATH, SELF_NS_PATH};
pub use self::{
    lifecycle::NetworkNamespace,
    nsid::{
        NetnsAssignNsidRequest, NetnsGetNsidRequest, NetnsHandle,
        NsidAssignment,
    },
};
