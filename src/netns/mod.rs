// SPDX-License-Identifier: MIT

//! Network namespace lifecycle and NSID operations.

mod lifecycle;
mod named;
mod nsid;

pub use self::{
    lifecycle::NetworkNamespace,
    named::{NETNS_PATH, NONE_FS, SELF_NS_PATH},
    nsid::{
        NetnsAssignNsidRequest, NetnsGetNsidRequest, NetnsHandle,
        NsidAssignment,
    },
};
