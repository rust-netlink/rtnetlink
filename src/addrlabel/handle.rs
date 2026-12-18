// SPDX-License-Identifier: MIT

use netlink_packet_route::addrlabel::AddrLabelMessage;

use crate::{
    AddrLabelDelRequest, AddrLabelDumpRequest, AddrLabelNewRequest, Handle,
};

#[derive(Debug, Clone)]
pub struct AddrLabelHandle(Handle);

impl AddrLabelHandle {
    pub fn new(handle: Handle) -> Self {
        AddrLabelHandle(handle)
    }

    /// List IPv6 address labels (equivalent to `ip -6 addrlabel show`).
    pub fn dump(&self) -> AddrLabelDumpRequest {
        AddrLabelDumpRequest::new(self.0.clone())
    }

    /// Add an address label (equivalent to `ip addrlabel add`).
    ///
    /// The [AddrLabelMessage] can be built with
    /// [crate::AddrLabelMessageBuilder].
    pub fn add(&self, message: AddrLabelMessage) -> AddrLabelNewRequest {
        AddrLabelNewRequest::new(self.0.clone(), message)
    }

    /// Delete an address label (equivalent to `ip addrlabel del`).
    ///
    /// The [AddrLabelMessage] can be built with
    /// [crate::AddrLabelMessageBuilder].
    pub fn del(&self, message: AddrLabelMessage) -> AddrLabelDelRequest {
        AddrLabelDelRequest::new(self.0.clone(), message)
    }
}
