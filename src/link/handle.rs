// SPDX-License-Identifier: MIT

use super::{
    AfstatsRequest, LinkDelPropRequest, LinkDelRequest, LinkGetRequest,
    LinkNewPropRequest, LinkNewRequest, LinkSetRequest, LinkUnspec,
};
use crate::{
    packet_core::{NLM_F_ACK, NLM_F_REQUEST},
    packet_route::link::LinkMessage,
    Handle,
};

#[derive(Debug, Clone)]
pub struct LinkHandle(Handle);

impl LinkHandle {
    pub fn new(handle: Handle) -> Self {
        LinkHandle(handle)
    }

    /// Build an `RTM_SETLINK` request.
    ///
    /// `RTM_SETLINK` is not the message used by `ip link set`; iproute2 sends
    /// `RTM_NEWLINK` for both `ip link set` and `ip link change`. Use
    /// [`LinkHandle::change()`] for ordinary interface changes.
    ///
    /// The kernel handles `RTM_SETLINK` through `rtnl_setlink()`, which applies
    /// common link attributes but does not invoke link-kind or slave-kind
    /// `changelink` callbacks. This narrower path is still required for some
    /// operations, such as bridge VLAN configuration. Use
    /// [`LinkHandle::set_port()`] for bridge or bond port configuration.
    pub fn set(&self, message: LinkMessage) -> LinkSetRequest {
        LinkSetRequest::new(self.0.clone(), message)
    }

    pub fn add(&self, message: LinkMessage) -> LinkNewRequest {
        LinkNewRequest::new(self.0.clone(), message)
    }

    /// Build an `RTM_NEWLINK` request equivalent to `ip link set`.
    ///
    /// The request does not set `NLM_F_CREATE` or `NLM_F_REPLACE`, so the
    /// kernel uses its existing-link change path and invokes kind-specific
    /// `changelink` callbacks. This is the canonical method for changing an
    /// existing interface.
    ///
    /// Use [`LinkHandle::set()`] for operations that specifically require
    /// `RTM_SETLINK`.
    pub fn change(&self, message: LinkMessage) -> LinkNewRequest {
        LinkNewRequest::new(self.0.clone(), message)
            .set_flags(NLM_F_REQUEST | NLM_F_ACK)
    }

    /// Build an `RTM_NEWLINKPROP` request from `message`.
    pub fn property_add(&self, message: LinkMessage) -> LinkNewPropRequest {
        LinkNewPropRequest::new(self.0.clone(), message)
    }

    /// Build an empty `RTM_NEWLINKPROP` request for the given interface index.
    pub fn property_add_ifindex(&self, ifindex: u32) -> LinkNewPropRequest {
        self.property_add(LinkUnspec::new_with_ifindex(ifindex).build())
    }

    /// Add alternative names to the link with the given interface index.
    ///
    /// This is equivalent to `ip link property add altname NAME dev LINK`.
    /// The names may be owned or borrowed strings.
    pub fn property_add_altname(
        &self,
        ifindex: u32,
        alt_ifnames: impl IntoIterator<Item = impl AsRef<str>>,
    ) -> LinkNewPropRequest {
        self.property_add(
            LinkUnspec::new_with_ifindex(ifindex)
                .alt_ifname(alt_ifnames)
                .build(),
        )
    }

    /// Build an `RTM_DELLINKPROP` request from `message`.
    pub fn property_del(&self, message: LinkMessage) -> LinkDelPropRequest {
        LinkDelPropRequest::new(self.0.clone(), message)
    }

    /// Build an empty `RTM_DELLINKPROP` request for the given interface index.
    pub fn property_del_ifindex(&self, ifindex: u32) -> LinkDelPropRequest {
        self.property_del(LinkUnspec::new_with_ifindex(ifindex).build())
    }

    /// Remove alternative names from the link with the given interface index.
    ///
    /// This is equivalent to `ip link property del altname NAME dev LINK`.
    /// The names may be owned or borrowed strings.
    pub fn property_del_altname(
        &self,
        ifindex: u32,
        alt_ifnames: impl IntoIterator<Item = impl AsRef<str>>,
    ) -> LinkDelPropRequest {
        self.property_del(
            LinkUnspec::new_with_ifindex(ifindex)
                .alt_ifname(alt_ifnames)
                .build(),
        )
    }

    /// Build a generic `RTM_DELLINK` request from `message`.
    ///
    /// `RTM_DELLINK` is not limited to deleting a whole link. The kernel also
    /// uses it to remove bridge VLAN entries when the message carries bridge
    /// `AF_SPEC` attributes, as built by `LinkBridgeVlan`. For the common
    /// operation of deleting a link by index, use
    /// [`LinkHandle::del_ifindex()`].
    pub fn del(&self, message: LinkMessage) -> LinkDelRequest {
        LinkDelRequest::new(self.0.clone(), message)
    }

    /// Delete the link with the given interface index.
    pub fn del_ifindex(&self, ifindex: u32) -> LinkDelRequest {
        self.del(LinkUnspec::new_with_ifindex(ifindex).build())
    }

    /// Perform a general `RTM_GETLINK` request.
    ///
    /// Without a selector this dumps links. Calling
    /// [`LinkGetRequest::match_ifindex`] or [`LinkGetRequest::match_name`]
    /// turns it into an exact lookup.
    pub fn get(&self) -> LinkGetRequest {
        LinkGetRequest::new(self.0.clone())
    }

    /// Dump links (equivalent to `ip link show`).
    ///
    /// The kernel supports filtering the dump by master interface and link
    /// kind even without strict checking. Calling
    /// [`LinkGetRequest::match_name`] or [`LinkGetRequest::match_ifindex`]
    /// changes the request into an exact lookup; any master or kind filter is
    /// then checked in userspace.
    pub fn dump(&self) -> LinkGetRequest {
        LinkGetRequest::new(self.0.clone())
    }

    /// Retrieve address-family specific statistics (equivalent to `ip link
    /// afstats`)
    pub fn afstats(&self) -> AfstatsRequest {
        AfstatsRequest::new(self.0.clone())
    }

    /// Build an `RTM_NEWLINK` request for bridge or bond port configuration.
    ///
    /// This sends `NLM_F_REQUEST | NLM_F_ACK` without create or replace flags,
    /// allowing the kernel to invoke the link kind's `changelink` callback.
    /// It is equivalent to [`LinkHandle::change()`] but states the bridge or
    /// bond port intent explicitly.
    ///
    /// [`LinkHandle::set()`] cannot perform these kind-specific changes.
    pub fn set_port(&self, message: LinkMessage) -> LinkNewRequest {
        LinkNewRequest::new(self.0.clone(), message)
            .set_flags(NLM_F_REQUEST | NLM_F_ACK)
    }
}
