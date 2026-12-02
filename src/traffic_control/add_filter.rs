// SPDX-License-Identifier: MIT

use futures_util::stream::StreamExt;

use super::target::{set_chain, set_parent, TcTarget};
use crate::{
    packet_core::{NetlinkMessage, NLM_F_ACK, NLM_F_CREATE, NLM_F_REQUEST},
    packet_route::{
        tc::{
            TcAction, TcActionAttribute, TcActionGeneric, TcActionMirror,
            TcActionMirrorOption, TcActionOption, TcActionType, TcAttribute,
            TcFilterU32, TcFilterU32Option, TcHandle, TcMessage, TcMirror,
            TcMirrorActionType, TcOption, TcU32Key, TcU32Selector,
            TcU32SelectorFlags,
        },
        RouteNetlinkMessage,
    },
    try_nl, Error, Handle,
};

const ETH_P_ALL: u16 = 0x0003;

#[derive(Debug, Clone)]
pub struct TrafficFilterNewRequest {
    handle: Handle,
    message: TcMessage,
    flags: u16,
}

impl TrafficFilterNewRequest {
    pub(crate) fn new(handle: Handle, message: TcMessage, flags: u16) -> Self {
        let mut ret = Self {
            handle,
            message,
            flags: NLM_F_REQUEST | NLM_F_ACK | flags,
        };
        ret.apply_default_protocol();
        ret
    }

    /// Override the netlink header flags for this request.
    ///
    /// This replaces the default flags and any operation flags selected by
    /// the [`TrafficFilterHandle`](crate::TrafficFilterHandle) method that
    /// created this request.
    pub fn set_flags(mut self, flags: u16) -> Self {
        self.flags = flags;
        self.apply_default_protocol();
        self
    }

    fn apply_default_protocol(&mut self) {
        if (self.flags & NLM_F_CREATE != 0)
            && (self.message.header.info & 0xffff == 0)
        {
            self.message.header.info = u32::from(ETH_P_ALL.to_be());
        }
    }

    /// Return a mutable reference to the request message.
    pub fn message_mut(&mut self) -> &mut TcMessage {
        &mut self.message
    }

    /// Execute the request
    pub async fn execute(self) -> Result<(), Error> {
        let Self {
            mut handle,
            message,
            flags,
        } = self;

        let mut req = NetlinkMessage::from(
            RouteNetlinkMessage::NewTrafficFilter(message),
        );
        req.header.flags = flags;

        let mut response = handle.request(req)?;
        while let Some(message) = response.next().await {
            try_nl!(message);
        }
        Ok(())
    }

    /// Set the target of the request.
    pub fn target(mut self, target: TcTarget) -> Self {
        target.apply(&mut self.message);
        self
    }

    /// Restrict the request to the given interface index.
    /// Equivalent to `dev STRING`, dev and block are mutually exclusive.
    pub fn dev(self, index: u32) -> Self {
        self.target(TcTarget::Dev(index))
    }

    /// Restrict the request to the given block index.
    /// Equivalent to `block BLOCK_INDEX`.
    pub fn block(self, block_index: u32) -> Self {
        self.target(TcTarget::Block(block_index))
    }

    /// Set parent.
    /// Equivalent to `[ root | ingress | egress | parent CLASSID ]`.
    ///
    /// Setting a parent cancels a previous block target.
    pub fn parent(mut self, parent: u32) -> Self {
        set_parent(&mut self.message, parent.into());
        self
    }

    /// Set parent to root.
    pub fn root(mut self) -> Self {
        set_parent(&mut self.message, TcHandle::ROOT);
        self
    }

    /// Set parent to the ingress filter parent.
    pub fn parent_ingress(mut self) -> Self {
        set_parent(
            &mut self.message,
            TcHandle::new(0xffff, TcHandle::MIN_INGRESS),
        );
        self
    }

    /// Set parent to the egress filter parent.
    pub fn parent_egress(mut self) -> Self {
        set_parent(
            &mut self.message,
            TcHandle::new(0xffff, TcHandle::MIN_EGRESS),
        );
        self
    }

    /// Set the chain index.
    pub fn chain(mut self, chain: u32) -> Self {
        set_chain(&mut self.message, chain);
        self
    }

    /// Set priority.
    /// Equivalent to `priority PRIO` or `pref PRIO`.
    pub fn priority(mut self, priority: u16) -> Self {
        self.message.header.info =
            (u32::from(priority) << 16) | (self.message.header.info & 0xffff);
        self
    }

    /// Set protocol.
    /// Equivalent to `protocol PROT`.
    ///
    /// The protocol is converted to network byte order.
    /// Default: ETH_P_ALL 0x0003, see llproto_names at iproute2/lib/ll_proto.c.
    pub fn protocol(mut self, protocol: u16) -> Self {
        self.message.header.info = (self.message.header.info & 0xffff_0000)
            | u32::from(protocol.to_be());
        self
    }

    /// The 32bit filter allows to match arbitrary bitfields in the packet.
    /// Equivalent to `tc filter ... u32`.
    pub fn u32(mut self, options: &[TcFilterU32Option]) -> Result<Self, Error> {
        if self
            .message
            .attributes
            .iter()
            .any(|nla| matches!(nla, TcAttribute::Kind(_)))
        {
            return Err(Error::InvalidNla(
                "message kind has already been set.".to_string(),
            ));
        }
        self.message
            .attributes
            .push(TcAttribute::Kind(TcFilterU32::KIND.to_string()));
        let mut nla_opts = Vec::new();
        for opt in options {
            nla_opts.push(TcOption::U32(opt.clone()));
        }
        self.message.attributes.push(TcAttribute::Options(nla_opts));
        Ok(self)
    }

    /// Use u32 to implement traffic redirect.
    /// Equivalent to
    /// `tc filter add [dev source] [parent ffff:] [protocol all] \
    ///     u32 match u8 0 0 action mirred egress redirect dev dest`
    /// The caller must set a compatible `parent`; the protocol defaults to
    /// `ETH_P_ALL` for create requests.
    pub fn redirect(self, dst_index: u32) -> Result<Self, Error> {
        let mut sel_na = TcU32Selector::default();
        sel_na.flags = TcU32SelectorFlags::Terminal;
        sel_na.nkeys = 1;
        sel_na.keys = vec![TcU32Key::default()];
        let mut tc_mirror_nla = TcMirror::default();
        tc_mirror_nla.generic = TcActionGeneric::default();
        tc_mirror_nla.generic.action = TcActionType::Stolen;
        tc_mirror_nla.eaction = TcMirrorActionType::EgressRedir;
        tc_mirror_nla.ifindex = dst_index;
        let mut action_nla = TcAction::default();
        action_nla.attributes = vec![
            TcActionAttribute::Kind(TcActionMirror::KIND.to_string()),
            TcActionAttribute::Options(vec![TcActionOption::Mirror(
                TcActionMirrorOption::Parms(tc_mirror_nla),
            )]),
        ];
        let u32_nla = vec![
            TcFilterU32Option::Selector(sel_na),
            TcFilterU32Option::Action(vec![action_nla]),
        ];
        self.u32(&u32_nla)
    }
}

#[cfg(test)]
mod test {
    use std::{fs::File, os::fd::AsFd, path::Path};

    use futures_util::stream::TryStreamExt;
    use nix::sched::{setns, CloneFlags};
    use tokio::runtime::Runtime;

    use crate::{
        new_connection,
        packet_route::{
            link::LinkMessage,
            tc::{
                TcAttribute, TcFilterU32, TcFilterU32Option, TcOption,
                TcU32Key, TcU32SelectorFlags,
            },
        },
        Handle, LinkVeth, NetworkNamespace, NETNS_PATH, SELF_NS_PATH,
    };

    const TEST_NS: &str = "netlink_test_filter_ns";
    const TEST_VETH_1: &str = "test_veth_1";
    const TEST_VETH_2: &str = "test_veth_2";
    const ETH_P_ALL: u16 = 0x0003;
    const ETH_P_IP: u16 = 0x0800;
    const ETH_P_IPV6: u16 = 0x86dd;
    const TEST_PARENT: u32 = 0xffff0000;

    struct Netns {
        path: String,
        _cur: File,
        last: File,
    }

    impl Netns {
        async fn new(path: &str) -> Self {
            // record current ns
            let last = File::open(Path::new(SELF_NS_PATH)).unwrap();

            // create new ns
            NetworkNamespace::add(path.to_string()).await.unwrap();

            // entry new ns
            let ns_path = Path::new(NETNS_PATH);
            let file = File::open(ns_path.join(path)).unwrap();
            setns(file.as_fd(), CloneFlags::CLONE_NEWNET).unwrap();

            Self {
                path: path.to_string(),
                _cur: file,
                last,
            }
        }
    }
    impl Drop for Netns {
        fn drop(&mut self) {
            println!("exit ns: {}", self.path);
            setns(self.last.as_fd(), CloneFlags::CLONE_NEWNET).unwrap();

            let ns_path = Path::new(NETNS_PATH).join(&self.path);
            nix::mount::umount2(&ns_path, nix::mount::MntFlags::MNT_DETACH)
                .unwrap();
            nix::unistd::unlink(&ns_path).unwrap();
            // _cur File will be closed auto
            // Since there is no async drop, NetworkNamespace::del cannot be
            // called here. Dummy interface will be deleted
            // automatically after netns is deleted.
        }
    }

    async fn setup_env() -> (Handle, LinkMessage, LinkMessage, Netns) {
        let netns = Netns::new(TEST_NS).await;

        // Notice: The Handle can only be created after the setns, so that the
        // Handle is the connection within the new ns.
        let (connection, handle, _) = new_connection().unwrap();
        tokio::spawn(connection);
        handle
            .link()
            .add(LinkVeth::new(TEST_VETH_1, TEST_VETH_2).build())
            .execute()
            .await
            .unwrap();

        let mut links = handle
            .link()
            .get()
            .match_name(TEST_VETH_1.to_string())
            .execute();
        let link1 = links.try_next().await.unwrap();
        links = handle
            .link()
            .get()
            .match_name(TEST_VETH_2.to_string())
            .execute();
        let link2 = links.try_next().await.unwrap();
        (handle, link1.unwrap(), link2.unwrap(), netns)
    }

    async fn test_async_new_filter() {
        let (handle, test1, test2, _netns) = setup_env().await;
        handle
            .qdisc()
            .add_iface(test1.header.index)
            .ingress_qdisc()
            .execute()
            .await
            .unwrap();

        handle
            .qdisc()
            .add_iface(test2.header.index)
            .ingress_qdisc()
            .execute()
            .await
            .unwrap();

        handle
            .traffic_filter()
            .add_iface(test1.header.index)
            .parent(TEST_PARENT)
            .priority(0x1234)
            .protocol(ETH_P_IP)
            .redirect(test2.header.index)
            .unwrap()
            .execute()
            .await
            .unwrap();

        handle
            .traffic_filter()
            .add_iface(test1.header.index)
            .parent(TEST_PARENT)
            .protocol(ETH_P_IPV6)
            .priority(0x5678)
            .redirect(test2.header.index)
            .unwrap()
            .execute()
            .await
            .unwrap();

        // Creating a filter defaults to ETH_P_ALL.
        handle
            .traffic_filter()
            .add_iface(test1.header.index)
            .parent(TEST_PARENT)
            .redirect(test2.header.index)
            .unwrap()
            .execute()
            .await
            .unwrap();

        // Verify that attempting to set 2 redirects causes and error
        assert!(handle
            .traffic_filter()
            .add_iface(test1.header.index)
            .parent(TEST_PARENT)
            .protocol(0x0003)
            .redirect(test2.header.index)
            .unwrap()
            .redirect(test1.header.index)
            .is_err());

        let mut filters_iter = handle
            .traffic_filter()
            .get()
            .dev(test1.header.index)
            .root()
            .execute();

        let expected_first =
            (u32::from(0x1234_u16) << 16) | u32::from(ETH_P_IP.to_be());
        let expected_second =
            (u32::from(0x5678_u16) << 16) | u32::from(ETH_P_IPV6.to_be());
        let mut found = false;
        let mut found_second = false;
        let mut found_default_protocol = false;
        while let Some(nl_msg) = filters_iter.try_next().await.unwrap() {
            let Some(selector) = nl_msg.attributes.iter().find_map(|attr| {
                let TcAttribute::Options(options) = attr else {
                    return None;
                };
                options.iter().find_map(|option| match option {
                    TcOption::U32(TcFilterU32Option::Selector(selector)) => {
                        Some(selector)
                    }
                    _ => None,
                })
            }) else {
                continue;
            };
            let info = nl_msg.header.info;
            if info == expected_second {
                found_second = true;
            }
            if u16::from_be(info as u16) == ETH_P_ALL {
                found_default_protocol = true;
            }
            if info == expected_first {
                let mut attrs = nl_msg.attributes.iter();
                assert!(attrs.any(|attr| {
                    matches!(
                        attr,
                        TcAttribute::Kind(kind) if kind == TcFilterU32::KIND
                    )
                }));
                assert!(nl_msg
                    .attributes
                    .iter()
                    .any(|attr| matches!(attr, TcAttribute::Chain(_))));
                assert_eq!(selector.flags, TcU32SelectorFlags::Terminal);
                assert_eq!(selector.nkeys, 1);
                assert_eq!(selector.keys.len(), 1);
                assert_eq!(selector.keys[0], TcU32Key::default());
                found = true;
            }
        }
        if !found {
            panic!(
                "not found filter with priority 0x1234 and protocol \
                 ETH_P_IP on interface {}",
                test1.header.index
            );
        }
        assert!(
            found_second,
            "protocol was overwritten when priority was set after it"
        );
        assert!(
            found_default_protocol,
            "created filter did not default to ETH_P_ALL"
        );
    }

    #[test]
    fn test_new_filter() {
        Runtime::new().unwrap().block_on(test_async_new_filter());
    }
}
