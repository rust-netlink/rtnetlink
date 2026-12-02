// SPDX-License-Identifier: MIT

use std::net::IpAddr;

use netlink_packet_route::neighbour::NeighbourMessage;

use crate::{
    Handle, NeighbourDelRequest, NeighbourGetRequest, NeighbourMessageBuilder,
    NeighbourNewRequest,
};

#[derive(Debug, Clone)]
pub struct NeighbourHandle(Handle);

impl NeighbourHandle {
    pub fn new(handle: Handle) -> Self {
        NeighbourHandle(handle)
    }

    /// List neighbour entries (equivalent to `ip neighbour show`)
    pub fn get(&self) -> NeighbourGetRequest {
        NeighbourGetRequest::new(self.0.clone())
    }

    /// Add a new neighbour entry (equivalent to `ip neighbour add`).
    ///
    /// The [NeighbourMessage] can be built with
    /// [crate::NeighbourMessageBuilder].
    pub fn add(&self, message: NeighbourMessage) -> NeighbourNewRequest {
        NeighbourNewRequest::new(self.0.clone(), message)
    }

    /// Add a new neighbour entry (equivalent to `ip neighbour add`).
    ///
    /// This builds a [NeighbourMessage] with [NeighbourMessageBuilder].
    pub fn add_neigh(
        &self,
        ifindex: u32,
        destination: IpAddr,
    ) -> NeighbourNewRequest {
        self.add(build_neigh_message(ifindex, destination))
    }

    /// Delete a neighbour entry (equivalent to `ip neighbour delete`)
    pub fn del(&self, message: NeighbourMessage) -> NeighbourDelRequest {
        NeighbourDelRequest::new(self.0.clone(), message)
    }

    /// Delete a neighbour entry (equivalent to `ip neighbour delete`).
    ///
    /// This builds a [NeighbourMessage] with [NeighbourMessageBuilder].
    pub fn del_neigh(
        &self,
        ifindex: u32,
        destination: IpAddr,
    ) -> NeighbourDelRequest {
        self.del(build_neigh_message(ifindex, destination))
    }

    #[cfg(not(target_os = "freebsd"))]
    /// Add a new fdb entry (equivalent to `bridge fdb add`).
    ///
    /// This builds a [NeighbourMessage] with [NeighbourMessageBuilder].
    pub fn add_fdb(&self, ifindex: u32, lla: &[u8]) -> NeighbourNewRequest {
        self.add(build_fdb_message(ifindex, lla))
    }

    #[cfg(not(target_os = "freebsd"))]
    /// Delete a fdb entry (equivalent to `bridge fdb del`).
    ///
    /// This builds a [NeighbourMessage] with [NeighbourMessageBuilder].
    pub fn del_fdb(&self, ifindex: u32, lla: &[u8]) -> NeighbourDelRequest {
        self.del(build_fdb_message(ifindex, lla))
    }
}

fn build_neigh_message(ifindex: u32, destination: IpAddr) -> NeighbourMessage {
    NeighbourMessageBuilder::new()
        .ifindex(ifindex)
        .destination(destination)
        .build()
}

#[cfg(not(target_os = "freebsd"))]
fn build_fdb_message(ifindex: u32, lla: &[u8]) -> NeighbourMessage {
    NeighbourMessageBuilder::new()
        .ifindex(ifindex)
        .link_layer_address(lla)
        .build()
}
