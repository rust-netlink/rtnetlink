// SPDX-License-Identifier: MIT

use futures_util::stream::StreamExt;

use crate::{
    packet_core::{NetlinkMessage, NLM_F_ACK, NLM_F_CREATE, NLM_F_REQUEST},
    packet_route::{tc::TcMessage, RouteNetlinkMessage},
    try_nl, Error, Handle,
};

const ETH_P_ALL: u16 = 0x0003;

#[derive(Debug, Clone)]
#[must_use]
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
        Handle, LinkVeth, NetworkNamespace, TcMessageBuilder, NETNS_PATH,
        SELF_NS_PATH,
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
        let message = TcMessageBuilder::with_dev(test1.header.index)
            .ingress_qdisc()
            .build();
        handle.qdisc().add(message).execute().await.unwrap();

        let message = TcMessageBuilder::with_dev(test2.header.index)
            .ingress_qdisc()
            .build();
        handle.qdisc().add(message).execute().await.unwrap();

        let message = TcMessageBuilder::with_dev(test1.header.index)
            .parent(TEST_PARENT)
            .priority(0x1234)
            .protocol(ETH_P_IP)
            .redirect(test2.header.index)
            .unwrap()
            .build();
        handle
            .traffic_filter()
            .add(message)
            .execute()
            .await
            .unwrap();

        let message = TcMessageBuilder::with_dev(test1.header.index)
            .parent(TEST_PARENT)
            .protocol(ETH_P_IPV6)
            .priority(0x5678)
            .redirect(test2.header.index)
            .unwrap()
            .build();
        handle
            .traffic_filter()
            .add(message)
            .execute()
            .await
            .unwrap();

        // Creating a filter defaults to ETH_P_ALL.
        let message = TcMessageBuilder::with_dev(test1.header.index)
            .parent(TEST_PARENT)
            .redirect(test2.header.index)
            .unwrap()
            .build();
        handle
            .traffic_filter()
            .add(message)
            .execute()
            .await
            .unwrap();

        // Verify that attempting to set 2 redirects causes and error
        assert!(TcMessageBuilder::with_dev(test1.header.index)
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
