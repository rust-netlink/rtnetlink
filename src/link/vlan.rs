// SPDX-License-Identifier: MIT

use crate::{
    packet_route::link::{
        InfoData, InfoKind, InfoVlan, InfoVlanFlags, VlanFlags, VlanProtocol,
        VlanQosMapping, VlanQosMappingEntry,
    },
    LinkMessageBuilder,
};

/// A quality-of-service mapping between the internal priority `from` to the
/// external vlan priority `to`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct QosMapping {
    pub from: u32,
    pub to: u32,
}

impl QosMapping {
    /// Create a new QoS mapping.
    pub fn new(from: u32, to: u32) -> Self {
        Self { from, to }
    }
}

impl From<(u32, u32)> for QosMapping {
    fn from((from, to): (u32, u32)) -> Self {
        Self::new(from, to)
    }
}

impl From<QosMapping> for VlanQosMapping {
    fn from(QosMapping { from, to }: QosMapping) -> Self {
        Self::Mapping(VlanQosMappingEntry::new(from, to))
    }
}

/// Represent VLAN interface.
/// Example code on creating a VLAN interface
/// ```no_run
/// use rtnetlink::{new_connection, LinkVlan};
/// #[tokio::main]
/// async fn main() -> Result<(), String> {
///     let (connection, handle, _) = new_connection().unwrap();
///     tokio::spawn(connection);
///
///     handle
///         .link()
///         .add(
///             LinkVlan::new("vlan100", 10, 100)
///                 .up()
///                 .build()
///         )
///         .execute()
///         .await
///         .map_err(|e| format!("{e}"))
/// }
/// ```
///
/// Please check `LinkMessageBuilder::<LinkVlan>` for more detail.
#[derive(Clone, Default, Debug)]
#[non_exhaustive]
pub struct LinkVlan;

impl LinkVlan {
    /// Wrapper of `LinkMessageBuilder::<LinkVlan>::new().id().dev()`
    pub fn new(
        name: impl Into<String>,
        base_iface_index: u32,
        vlan_id: u16,
    ) -> LinkMessageBuilder<Self> {
        LinkMessageBuilder::<LinkVlan>::new(name)
            .id(vlan_id)
            .link(base_iface_index)
    }
}

impl LinkMessageBuilder<LinkVlan> {
    /// Create [LinkMessageBuilder] for VLAN
    pub fn new(name: impl Into<String>) -> Self {
        LinkMessageBuilder::<LinkVlan>::new_with_info_kind(InfoKind::Vlan)
            .name(name)
    }

    pub fn append_info_data(mut self, info: InfoVlan) -> Self {
        if let InfoData::Vlan(infos) = self
            .info_data
            .get_or_insert_with(|| InfoData::Vlan(Vec::new()))
        {
            infos.push(info);
        }
        self
    }

    /// VLAN ID
    pub fn id(self, vlan_id: u16) -> Self {
        self.append_info_data(InfoVlan::Id(vlan_id))
    }

    /// VLAN protocol
    pub fn protocol(self, protocol: VlanProtocol) -> Self {
        self.append_info_data(InfoVlan::Protocol(protocol))
    }

    /// VLAN flags
    pub fn flags(self, flags: VlanFlags, mask: VlanFlags) -> Self {
        self.append_info_data(InfoVlan::Flags(InfoVlanFlags::new(flags, mask)))
    }

    /// ingress QoS and egress QoS
    pub fn qos<I, E>(self, ingress_qos: I, egress_qos: E) -> Self
    where
        I: IntoIterator<Item = QosMapping>,
        E: IntoIterator<Item = QosMapping>,
    {
        let mut ret = self;
        let ingress: Vec<_> =
            ingress_qos.into_iter().map(VlanQosMapping::from).collect();
        if !ingress.is_empty() {
            ret = ret.append_info_data(InfoVlan::IngressQos(ingress));
        }

        let egress: Vec<_> =
            egress_qos.into_iter().map(VlanQosMapping::from).collect();

        if !egress.is_empty() {
            ret = ret.append_info_data(InfoVlan::EgressQos(egress));
        }
        ret
    }
}
