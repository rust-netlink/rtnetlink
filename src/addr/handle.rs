// SPDX-License-Identifier: MIT

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use netlink_packet_route::address::AddressMessage;

use super::{AddressDelRequest, AddressGetRequest, AddressNewRequest};
use crate::{AddressMessageBuilder, Handle};

#[derive(Debug, Clone)]
pub struct AddressHandle(Handle);

impl AddressHandle {
    pub fn new(handle: Handle) -> Self {
        AddressHandle(handle)
    }

    /// Retrieve the list of ip addresses (equivalent to `ip addr show`)
    pub fn get(&self) -> AddressGetRequest {
        AddressGetRequest::new(self.0.clone())
    }

    /// Add an ip address on an interface (equivalent to `ip addr add`).
    ///
    /// The [AddressMessage] can be built with
    /// [crate::AddressMessageBuilder].
    pub fn add(&self, message: AddressMessage) -> AddressNewRequest {
        AddressNewRequest::new(self.0.clone(), message)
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
    match address {
        IpAddr::V4(address) => AddressMessageBuilder::<Ipv4Addr>::new()
            .ifindex(ifindex)
            .address(address, prefix_len)
            .build(),
        IpAddr::V6(address) => AddressMessageBuilder::<Ipv6Addr>::new()
            .ifindex(ifindex)
            .address(address, prefix_len)
            .build(),
    }
}
