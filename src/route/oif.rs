// SPDX-License-Identifier: MIT

use std::collections::HashSet;

use futures_util::stream::StreamExt;
use netlink_packet_route::link::{
    InfoKind, LinkAttribute, LinkInfo, LinkMessage,
};

use crate::{Error, Handle};

/// Match an output interface the same way the kernel route dump filter does.
///
/// Besides an exact interface match, the kernel also matches interfaces
/// enslaved to an L3 master device such as a VRF.
#[derive(Debug, Clone, Default)]
pub(crate) struct OifMatcher {
    ifindex: u32,
    l3mdev_slaves: HashSet<u32>,
}

impl OifMatcher {
    pub(crate) fn new(ifindex: u32) -> Self {
        Self {
            ifindex,
            l3mdev_slaves: HashSet::new(),
        }
    }

    pub(crate) async fn resolve_l3mdev(
        &mut self,
        handle: &mut Handle,
    ) -> Result<(), Error> {
        let mut links =
            handle.link().dump().match_ifindex(self.ifindex).execute();
        let link = match links.next().await {
            Some(Ok(link)) => link,
            // An invalid interface index should produce no matches, not fail
            // the route dump.
            Some(Err(Error::NetlinkError(_))) | None => return Ok(()),
            Some(Err(err)) => return Err(err),
        };
        drop(links);

        if !link_is_vrf(&link) {
            return Ok(());
        }

        let mut slaves =
            handle.link().dump().match_master(self.ifindex).execute();
        while let Some(link) = slaves.next().await {
            self.l3mdev_slaves.insert(link?.header.index);
        }

        Ok(())
    }

    pub(crate) fn matches(&self, ifindex: u32) -> bool {
        ifindex == self.ifindex || self.l3mdev_slaves.contains(&ifindex)
    }
}

fn link_is_vrf(link: &LinkMessage) -> bool {
    link.attributes.iter().any(|attribute| {
        matches!(
            attribute,
            LinkAttribute::LinkInfo(infos)
                if infos.iter().any(|info| {
                    matches!(info, LinkInfo::Kind(InfoKind::Vrf))
                })
        )
    })
}

#[cfg(test)]
mod tests {
    use super::OifMatcher;

    #[test]
    fn matches_exact_and_l3mdev_slave_interfaces() {
        let mut matcher = OifMatcher::new(10);
        matcher.l3mdev_slaves.insert(7);

        assert!(matcher.matches(10));
        assert!(matcher.matches(7));
        assert!(!matcher.matches(8));
    }
}
