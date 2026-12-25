// SPDX-License-Identifier: MIT

use std::net::{IpAddr, Ipv6Addr};

use netlink_packet_route::address::AddressMessage;

use super::{
    AddressDelRequest, AddressDumpRequest, AddressLookupRequest,
    AddressNewRequest,
};
use crate::{
    flags::{replacement_flags, DEFAULT_NEW_FLAGS},
    AddressMessageBuilder, Handle,
};

#[derive(Debug, Clone)]
pub struct AddressHandle(Handle);

impl AddressHandle {
    pub fn new(handle: Handle) -> Self {
        AddressHandle(handle)
    }

    /// Dump addresses (equivalent to `ip addr show`).
    ///
    /// The dump can be filtered by address family and interface index. The
    /// kernel applies those filters when `NETLINK_GET_STRICT_CHK` is enabled;
    /// otherwise `execute()` applies them in userspace. Other criteria must be
    /// applied to the returned stream.
    pub fn dump(&self) -> AddressDumpRequest {
        AddressDumpRequest::new(self.0.clone())
    }

    /// Look up one IPv6 address.
    ///
    /// IPv4 does not provide a single-address `RTM_GETADDR` operation. Use
    /// [`AddressHandle::dump`] for IPv4 addresses.
    pub fn lookup(&self, address: Ipv6Addr) -> AddressLookupRequest {
        AddressLookupRequest::new(self.0.clone(), address)
    }

    /// Add an ip address on an interface (equivalent to `ip addr add`).
    ///
    /// The [AddressMessage] can be built with
    /// [crate::AddressMessageBuilder]. Use [`AddressHandle::replace`] for
    /// `ip addr replace`.
    pub fn add(&self, message: AddressMessage) -> AddressNewRequest {
        AddressNewRequest::new(self.0.clone(), message)
    }

    /// Replace an existing matching IP address, or create it if none exists
    /// (equivalent to `ip addr replace`).
    ///
    /// The [AddressMessage] can be built with
    /// [crate::AddressMessageBuilder].
    pub fn replace(&self, message: AddressMessage) -> AddressNewRequest {
        AddressNewRequest::new(self.0.clone(), message)
            .set_flags(replacement_flags(DEFAULT_NEW_FLAGS))
    }

    /// Add an ip address on an interface (equivalent to `ip addr add`).
    ///
    /// This builds an [AddressMessage] with [AddressMessageBuilder].
    pub fn add_ip(
        &self,
        ifindex: u32,
        address: IpAddr,
        prefix_len: u8,
    ) -> AddressNewRequest {
        self.add(build_address_message(ifindex, address, prefix_len))
    }

    /// Replace an existing matching IP address, or create it if none exists
    /// (equivalent to `ip addr replace`).
    ///
    /// This builds an [AddressMessage] with [AddressMessageBuilder].
    pub fn replace_ip(
        &self,
        ifindex: u32,
        address: IpAddr,
        prefix_len: u8,
    ) -> AddressNewRequest {
        self.replace(build_address_message(ifindex, address, prefix_len))
    }

    /// Delete the given address
    pub fn del(&self, address: AddressMessage) -> AddressDelRequest {
        AddressDelRequest::new(self.0.clone(), address)
    }

    /// Delete an ip address from an interface (equivalent to `ip addr del`).
    ///
    /// This builds an [AddressMessage] with [AddressMessageBuilder].
    pub fn del_ip(
        &self,
        ifindex: u32,
        address: IpAddr,
        prefix_len: u8,
    ) -> AddressDelRequest {
        self.del(build_address_message(ifindex, address, prefix_len))
    }
}

fn build_address_message(
    ifindex: u32,
    address: IpAddr,
    prefix_len: u8,
) -> AddressMessage {
    AddressMessageBuilder::<IpAddr>::new()
        .ifindex(ifindex)
        .address(address, prefix_len)
        .build()
}
