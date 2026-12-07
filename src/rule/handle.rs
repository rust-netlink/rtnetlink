// SPDX-License-Identifier: MIT

use netlink_packet_route::rule::RuleMessage;

use crate::{
    Handle, RuleDelRequest, RuleDumpRequest, RuleGetRequest, RuleNewRequest,
};

#[derive(Debug, Clone)]
pub struct RuleHandle(Handle);

impl RuleHandle {
    pub fn new(handle: Handle) -> Self {
        RuleHandle(handle)
    }

    /// Dump route rule entries (equivalent to `ip rule show`).
    ///
    /// This is the historical `get()` operation and preserves its behavior.
    pub fn get(&self) -> RuleGetRequest {
        RuleDumpRequest::new(self.0.clone())
    }

    /// Dump route rule entries (equivalent to `ip rule show`).
    ///
    /// The request defaults to the IPv4 address family. Use
    /// [`RuleDumpRequest::match_family`] to select another family. The kernel
    /// applies this family filter and this request has no userspace filtering
    /// fallback.
    pub fn dump(&self) -> RuleDumpRequest {
        RuleDumpRequest::new(self.0.clone())
    }

    /// Add a route rule entry (equivalent to `ip rule add`).
    ///
    /// The [RuleMessage] can be built with [crate::RuleMessageBuilder]. Linux
    /// does not implement replacement semantics for `RTM_NEWRULE`; use
    /// [`RuleHandle::del`] followed by [`RuleHandle::add`] if a rule must be
    /// replaced.
    pub fn add(&self, message: RuleMessage) -> RuleNewRequest {
        RuleNewRequest::new(self.0.clone(), message)
    }

    /// Delete the given route rule entry (equivalent to `ip rule del`)
    pub fn del(&self, rule: RuleMessage) -> RuleDelRequest {
        RuleDelRequest::new(self.0.clone(), rule)
    }
}
