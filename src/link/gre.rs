// SPDX-License-Identifier: MIT

use std::net::Ipv4Addr;

use crate::{
    packet_route::link::{
        ErSpanDir, ErSpanVersion, GreIoFlags, InfoData, InfoGre, InfoKind,
        TunnelEncapFlags, TunnelEncapType,
    },
    LinkMessageBuilder,
};

/// Represent GRE/Gretap interface (IPv4).
#[derive(Clone, Default, Debug)]
#[non_exhaustive]
pub struct LinkGre;

impl LinkGre {
    pub fn new(name: impl Into<String>) -> LinkMessageBuilder<Self> {
        LinkMessageBuilder::<LinkGre>::new_gre(name)
    }

    pub fn new_gretap(name: impl Into<String>) -> LinkMessageBuilder<Self> {
        LinkMessageBuilder::<LinkGre>::new_gretap(name)
    }

    pub fn new_erspan(name: impl Into<String>) -> LinkMessageBuilder<Self> {
        LinkMessageBuilder::<LinkGre>::new_erspan(name)
    }
}

impl LinkMessageBuilder<LinkGre> {
    pub fn new_gre(name: impl Into<String>) -> Self {
        LinkMessageBuilder::<LinkGre>::new_with_info_kind(InfoKind::GreTun)
            .name(name)
    }

    pub fn new_gretap(name: impl Into<String>) -> Self {
        LinkMessageBuilder::<LinkGre>::new_with_info_kind(InfoKind::GreTap)
            .name(name)
    }

    pub fn new_erspan(name: impl Into<String>) -> Self {
        LinkMessageBuilder::<LinkGre>::new_with_info_kind(InfoKind::ErSpan)
            .name(name)
    }

    fn append_info_data(self, info: InfoGre) -> Self {
        let mut ret = self;
        let kind = ret.info_kind.clone();
        if let InfoData::GreTun(infos)
        | InfoData::GreTap(infos)
        | InfoData::ErSpan(infos) =
            ret.info_data.get_or_insert_with(|| match kind {
                Some(InfoKind::GreTap) => InfoData::GreTap(Vec::new()),
                Some(InfoKind::ErSpan) => InfoData::ErSpan(Vec::new()),
                _ => InfoData::GreTun(Vec::new()),
            })
        {
            infos.push(info);
        }
        ret
    }

    pub fn local(self, addr: Ipv4Addr) -> Self {
        self.append_info_data(InfoGre::Local(addr))
    }

    pub fn remote(self, addr: Ipv4Addr) -> Self {
        self.append_info_data(InfoGre::Remote(addr))
    }

    pub fn ttl(self, ttl: u8) -> Self {
        self.append_info_data(InfoGre::Ttl(ttl))
    }

    pub fn tos(self, tos: u8) -> Self {
        self.append_info_data(InfoGre::Tos(tos))
    }

    pub fn pmtudisc(self, enabled: bool) -> Self {
        self.append_info_data(InfoGre::PathMtuDiscovery(enabled))
    }

    pub fn dev(self, ifindex: u32) -> Self {
        self.append_info_data(InfoGre::Link(ifindex))
    }

    pub fn collect_metadata(self, enabled: bool) -> Self {
        if enabled {
            self.append_info_data(InfoGre::CollectMetadata)
        } else {
            self
        }
    }

    pub fn fwmark(self, mark: u32) -> Self {
        self.append_info_data(InfoGre::FwMark(mark))
    }

    pub fn iflags(self, flags: GreIoFlags) -> Self {
        self.append_info_data(InfoGre::IFlags(flags))
    }

    pub fn oflags(self, flags: GreIoFlags) -> Self {
        self.append_info_data(InfoGre::OFlags(flags))
    }

    pub fn ikey(self, key: u32) -> Self {
        self.append_info_data(InfoGre::IKey(key))
    }

    pub fn okey(self, key: u32) -> Self {
        self.append_info_data(InfoGre::OKey(key))
    }

    pub fn encap_type(self, encap_type: TunnelEncapType) -> Self {
        self.append_info_data(InfoGre::EncapType(encap_type))
    }

    pub fn encap_sport(self, port: u16) -> Self {
        self.append_info_data(InfoGre::SourcePort(port))
    }

    pub fn encap_dport(self, port: u16) -> Self {
        self.append_info_data(InfoGre::DestinationPort(port))
    }

    pub fn encap_flags(self, flags: TunnelEncapFlags) -> Self {
        self.append_info_data(InfoGre::EncapFlags(flags))
    }

    pub fn erspan_index(self, index: u32) -> Self {
        self.append_info_data(InfoGre::ErSpanIndex(index))
    }

    pub fn erspan_ver(self, ver: ErSpanVersion) -> Self {
        self.append_info_data(InfoGre::ErSpanVer(ver))
    }

    pub fn erspan_dir(self, dir: ErSpanDir) -> Self {
        self.append_info_data(InfoGre::ErSpanDir(dir))
    }

    pub fn erspan_hwid(self, hwid: u16) -> Self {
        self.append_info_data(InfoGre::ErSpanHwId(hwid))
    }
}
