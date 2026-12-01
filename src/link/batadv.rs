// SPDX-License-Identifier: MIT

use crate::{
    packet_route::link::{InfoBatAdv, InfoData, InfoKind},
    LinkMessageBuilder,
};

/// Represent batadv interface.
#[derive(Clone, Default, Debug)]
#[non_exhaustive]
pub struct LinkBatAdv;

impl LinkBatAdv {
    pub fn new(name: impl Into<String>) -> LinkMessageBuilder<Self> {
        LinkMessageBuilder::<LinkBatAdv>::new(name)
    }
}

impl LinkMessageBuilder<LinkBatAdv> {
    pub fn new(name: impl Into<String>) -> Self {
        LinkMessageBuilder::<LinkBatAdv>::new_with_info_kind(InfoKind::BatAdv)
            .name(name)
    }

    fn append_info_data(self, info: InfoBatAdv) -> Self {
        let mut ret = self;
        if let InfoData::BatAdv(infos) = ret
            .info_data
            .get_or_insert_with(|| InfoData::BatAdv(Vec::new()))
        {
            infos.push(info);
        }
        ret
    }

    /// Set routing algorithm (`ra` in ip command).
    pub fn algo_name(self, name: impl Into<String>) -> Self {
        self.append_info_data(InfoBatAdv::AlgoName(name.into()))
    }
}
