// SPDX-License-Identifier: MIT

use std::net::IpAddr;

use netlink_packet_route::neighbour::NeighbourMessage;

use crate::{
    flags::{replacement_flags, DEFAULT_NEW_FLAGS},
    Handle, NeighbourDelRequest, NeighbourDumpRequest, NeighbourGetRequest,
    NeighbourLookupRequest, NeighbourMessageBuilder, NeighbourNewRequest,
};

#[derive(Debug, Clone)]
pub struct NeighbourHandle(Handle);

impl NeighbourHandle {
    pub fn new(handle: Handle) -> Self {
        NeighbourHandle(handle)
    }

    /// Dump neighbour entries (equivalent to `ip neighbour show`).
    ///
    /// This is the historical `get()` operation and preserves its behavior.
    pub fn get(&self) -> NeighbourGetRequest {
        NeighbourDumpRequest::new(self.0.clone())
    }

    /// Dump neighbour entries (equivalent to `ip neighbour show`).
    ///
    /// The kernel supports filtering the dump by family, proxy flag, interface
    /// index, and master interface even without strict checking. This request
    /// has no userspace filtering fallback. Other criteria must be applied to
    /// the returned stream.
    pub fn dump(&self) -> NeighbourDumpRequest {
        NeighbourDumpRequest::new(self.0.clone())
    }

    /// Look up one neighbour entry.
    pub fn lookup(
        &self,
        ifindex: u32,
        destination: IpAddr,
    ) -> NeighbourLookupRequest {
        NeighbourLookupRequest::new(
            self.0.clone(),
            Some(ifindex),
            destination,
            false,
        )
    }

    /// Look up one proxy neighbour entry.
    pub fn lookup_proxy(&self, destination: IpAddr) -> NeighbourLookupRequest {
        NeighbourLookupRequest::new(self.0.clone(), None, destination, true)
    }

    /// Add a new neighbour entry (equivalent to `ip neighbour add`).
    ///
    /// The [NeighbourMessage] can be built with
    /// [crate::NeighbourMessageBuilder]. Use [`NeighbourHandle::replace`] for
    /// `ip neighbour replace`.
    pub fn add(&self, message: NeighbourMessage) -> NeighbourNewRequest {
        NeighbourNewRequest::new(self.0.clone(), message)
    }

    /// Replace an existing matching neighbour entry, or create it if none
    /// exists (equivalent to `ip neighbour replace`).
    ///
    /// The [NeighbourMessage] can be built with
    /// [crate::NeighbourMessageBuilder].
    pub fn replace(&self, message: NeighbourMessage) -> NeighbourNewRequest {
        NeighbourNewRequest::new(self.0.clone(), message)
            .set_flags(replacement_flags(DEFAULT_NEW_FLAGS))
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
