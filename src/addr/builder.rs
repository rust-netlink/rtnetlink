// SPDX-License-Identifier: MIT

use std::{
    marker::PhantomData,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
};

use netlink_packet_route::{
    address::{
        AddressAttribute, AddressCacheInfo, AddressMessage, AddressProtocol,
        AddressScope,
    },
    AddressFamily,
};

use crate::Error;

#[derive(Debug, Clone)]
/// Helper struct for building [AddressMessage].
#[must_use]
pub struct AddressMessageBuilder<T> {
    message: AddressMessage,
    _phantom: PhantomData<T>,
}

impl<T> AddressMessageBuilder<T> {
    /// Create a new [AddressMessageBuilder] without specifying the address
    /// family.
    fn new_no_address_family() -> Self {
        AddressMessageBuilder {
            message: AddressMessage::default(),
            _phantom: PhantomData,
        }
    }

    /// Sets the interface index.
    pub fn ifindex(mut self, ifindex: u32) -> Self {
        self.message.header.index = ifindex;
        self
    }

    /// Sets the address scope (`ifa_scope`).
    pub fn scope(mut self, scope: AddressScope) -> Self {
        self.message.header.scope = scope;
        self
    }

    /// Sets the address protocol (`IFA_PROTO`).
    pub fn protocol(mut self, protocol: AddressProtocol) -> Self {
        self.message
            .attributes
            .push(AddressAttribute::Protocol(protocol));
        self
    }

    /// Sets the cache information (`IFA_CACHEINFO`).
    pub fn cache_info(mut self, cache_info: AddressCacheInfo) -> Self {
        self.message
            .attributes
            .push(AddressAttribute::CacheInfo(cache_info));
        self
    }

    /// Return a mutable reference to the message being built.
    pub fn get_mut(&mut self) -> &mut AddressMessage {
        &mut self.message
    }

    /// Append an arbitrary [AddressAttribute].
    pub fn append_attribute(mut self, attribute: AddressAttribute) -> Self {
        self.message.attributes.push(attribute);
        self
    }

    /// Builds [AddressMessage].
    pub fn build(self) -> AddressMessage {
        self.message
    }

    fn set_ipv4_address(&mut self, address: Ipv4Addr, prefix_len: u8) {
        self.message.header.prefix_len = prefix_len;

        if !address.is_multicast() {
            self.message
                .attributes
                .push(AddressAttribute::Address(address.into()));

            // The IFA_LOCAL address can be set to the same value as
            // IFA_ADDRESS.
            self.message
                .attributes
                .push(AddressAttribute::Local(address.into()));

            // Set the IFA_BROADCAST address as well.
            if prefix_len < 31 {
                let ip_addr = u32::from(address);
                let brd = Ipv4Addr::from(
                    (0xffff_ffff_u32) >> u32::from(prefix_len) | ip_addr,
                );
                self.message
                    .attributes
                    .push(AddressAttribute::Broadcast(brd));
            };
        }
    }

    fn set_ipv6_address(&mut self, address: Ipv6Addr, prefix_len: u8) {
        self.message.header.prefix_len = prefix_len;

        if address.is_multicast() {
            self.message
                .attributes
                .push(AddressAttribute::Multicast(address));
        } else {
            self.message
                .attributes
                .push(AddressAttribute::Address(address.into()));

            // The IFA_LOCAL address can be set to the same value as
            // IFA_ADDRESS.
            self.message
                .attributes
                .push(AddressAttribute::Local(address.into()));
        }
    }

    fn set_peer(&mut self, peer: IpAddr) {
        let peer = AddressAttribute::Address(peer);
        let mut replaced = false;
        self.message.attributes.retain_mut(|attribute| {
            if matches!(attribute, AddressAttribute::Address(_)) {
                if replaced {
                    false
                } else {
                    *attribute = peer.clone();
                    replaced = true;
                    true
                }
            } else {
                true
            }
        });
        if !replaced {
            self.message.attributes.push(peer);
        }
    }
}

impl Default for AddressMessageBuilder<Ipv4Addr> {
    fn default() -> Self {
        Self::new()
    }
}

impl AddressMessageBuilder<Ipv4Addr> {
    /// Create a new [AddressMessageBuilder] for IPv4 addresses.
    pub fn new() -> Self {
        let mut builder = Self::new_no_address_family();
        builder.message.header.family = AddressFamily::Inet;
        builder
    }

    /// Sets the address and prefix length.
    pub fn address(mut self, address: Ipv4Addr, prefix_len: u8) -> Self {
        self.set_ipv4_address(address, prefix_len);
        self
    }

    /// Sets the peer address (`IFA_ADDRESS`) for a point-to-point address.
    ///
    /// This replaces the `IFA_ADDRESS` attribute populated by
    /// [`Self::address`], so call this after setting the local address.
    pub fn peer(mut self, peer: Ipv4Addr) -> Self {
        self.set_peer(peer.into());
        self
    }
}

impl Default for AddressMessageBuilder<Ipv6Addr> {
    fn default() -> Self {
        Self::new()
    }
}

impl AddressMessageBuilder<Ipv6Addr> {
    /// Create a new [AddressMessageBuilder] for IPv6 addresses.
    pub fn new() -> Self {
        let mut builder = Self::new_no_address_family();
        builder.message.header.family = AddressFamily::Inet6;
        builder
    }

    /// Sets the address and prefix length.
    pub fn address(mut self, address: Ipv6Addr, prefix_len: u8) -> Self {
        self.set_ipv6_address(address, prefix_len);
        self
    }

    /// Sets the peer address (`IFA_ADDRESS`) for a point-to-point address.
    ///
    /// This replaces the `IFA_ADDRESS` attribute populated by
    /// [`Self::address`], so call this after setting the local address.
    pub fn peer(mut self, peer: Ipv6Addr) -> Self {
        self.set_peer(peer.into());
        self
    }
}

impl Default for AddressMessageBuilder<IpAddr> {
    fn default() -> Self {
        Self::new()
    }
}

impl AddressMessageBuilder<IpAddr> {
    /// Create a new [AddressMessageBuilder] whose address family is selected
    /// from the address passed to [`Self::address`].
    ///
    /// The family remains [AddressFamily::Unspec] until [`Self::address`] is
    /// called.
    pub fn new() -> Self {
        Self::new_no_address_family()
    }

    /// Sets the address and prefix length.
    pub fn address(mut self, address: IpAddr, prefix_len: u8) -> Self {
        match address {
            IpAddr::V4(address) => {
                self.message.header.family = AddressFamily::Inet;
                self.set_ipv4_address(address, prefix_len);
            }
            IpAddr::V6(address) => {
                self.message.header.family = AddressFamily::Inet6;
                self.set_ipv6_address(address, prefix_len);
            }
        }
        self
    }

    /// Sets the peer address (`IFA_ADDRESS`) for a point-to-point address.
    ///
    /// This replaces the `IFA_ADDRESS` attribute populated by
    /// [`Self::address`], so call this after setting the local address. The
    /// peer address must use the same address family as the local address.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidNla`] if `peer` does not use the same address
    /// family as the local address set by [`Self::address`].
    pub fn peer(mut self, peer: IpAddr) -> Result<Self, Error> {
        let peer_family = AddressFamily::from(peer);
        if self.message.header.family != peer_family {
            return Err(Error::InvalidNla(format!(
                "peer address {peer} does not use the same address family as \
                 the local address: expected {}, got {peer_family}",
                self.message.header.family,
            )));
        }
        self.set_peer(peer);
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_runtime_builder_matches_concrete(
        address: IpAddr,
        prefix_len: u8,
    ) {
        let ifindex = 5;
        let runtime = AddressMessageBuilder::<IpAddr>::new()
            .ifindex(ifindex)
            .address(address, prefix_len)
            .build();
        let concrete = match address {
            IpAddr::V4(address) => AddressMessageBuilder::<Ipv4Addr>::new()
                .ifindex(ifindex)
                .address(address, prefix_len)
                .build(),
            IpAddr::V6(address) => AddressMessageBuilder::<Ipv6Addr>::new()
                .ifindex(ifindex)
                .address(address, prefix_len)
                .build(),
        };

        assert_eq!(runtime, concrete);
    }

    #[test]
    fn runtime_builder_matches_concrete_builders() {
        for (address, prefix_len) in [
            (Ipv4Addr::new(192, 0, 2, 1).into(), 24),
            (Ipv4Addr::new(192, 0, 2, 1).into(), 31),
            (Ipv4Addr::new(224, 0, 0, 1).into(), 24),
            (Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1).into(), 64),
            (Ipv6Addr::new(0xff02, 0, 0, 0, 0, 0, 0, 1).into(), 128),
        ] {
            assert_runtime_builder_matches_concrete(address, prefix_len);
        }
    }

    #[test]
    fn default_builder_infers_family_from_address() {
        let builder: AddressMessageBuilder<IpAddr> =
            AddressMessageBuilder::default();
        let message =
            builder.address(IpAddr::V4(Ipv4Addr::LOCALHOST), 8).build();

        assert_eq!(message.header.family, AddressFamily::Inet);
        assert_eq!(message.header.prefix_len, 8);
    }

    #[test]
    fn scope_sets_message_header() {
        let message = AddressMessageBuilder::<Ipv4Addr>::new()
            .scope(AddressScope::Link)
            .build();

        assert_eq!(message.header.scope, AddressScope::Link);
    }

    #[test]
    fn peer_replaces_the_generated_address_attribute() {
        let local = Ipv4Addr::new(192, 0, 2, 1);
        let peer = Ipv4Addr::new(192, 0, 2, 2);
        let message = AddressMessageBuilder::<Ipv4Addr>::new()
            .address(local, 24)
            .peer(peer)
            .build();

        assert!(message
            .attributes
            .contains(&AddressAttribute::Address(peer.into())));
        assert!(message
            .attributes
            .contains(&AddressAttribute::Local(local.into())));
        assert_eq!(
            message
                .attributes
                .iter()
                .filter(|attribute| matches!(
                    attribute,
                    AddressAttribute::Address(_)
                ))
                .count(),
            1
        );
    }

    #[test]
    fn runtime_peer_replaces_the_generated_address_attribute() {
        let local = IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1));
        let peer = IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 2));
        let message = AddressMessageBuilder::<IpAddr>::new()
            .address(local, 64)
            .peer(peer)
            .unwrap()
            .build();

        assert!(message
            .attributes
            .contains(&AddressAttribute::Address(peer)));
        assert!(message.attributes.contains(&AddressAttribute::Local(local)));
        assert_eq!(
            message
                .attributes
                .iter()
                .filter(|attribute| matches!(
                    attribute,
                    AddressAttribute::Address(_)
                ))
                .count(),
            1
        );
    }

    #[test]
    fn runtime_peer_rejects_mismatched_address_family() {
        let local = IpAddr::V4(Ipv4Addr::new(198, 51, 100, 1));
        let peer = IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 2));
        let error = AddressMessageBuilder::<IpAddr>::new()
            .address(local, 24)
            .peer(peer)
            .unwrap_err();

        assert!(matches!(error, crate::Error::InvalidNla(_)));
    }

    #[test]
    fn protocol_and_cache_info_are_added_to_message() {
        let mut cache_info = AddressCacheInfo::default();
        cache_info.ifa_preferred = 100;
        cache_info.ifa_valid = 200;

        let message = AddressMessageBuilder::<Ipv4Addr>::new()
            .protocol(AddressProtocol::Other(42))
            .cache_info(cache_info)
            .build();

        assert_eq!(
            message.attributes,
            vec![
                AddressAttribute::Protocol(AddressProtocol::Other(42)),
                AddressAttribute::CacheInfo(cache_info),
            ]
        );
    }
}
