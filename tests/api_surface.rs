// SPDX-License-Identifier: MIT

//! Guards the crate's public API surface.
//!
//! Every public type must be nameable through the crate root, so users never
//! have to depend on the layout of private modules.

// The imports below exist only to prove the names are reachable.
#![allow(unused_imports)]

#[test]
fn crate_root_types_are_nameable() {
    #[cfg(any(
        target_os = "linux",
        target_os = "fuchsia",
        target_os = "android"
    ))]
    use rtnetlink::LinkBridgeVlan;
    use rtnetlink::{
        AddrLabelDelRequest, AddrLabelGetRequest, AddrLabelHandle,
        AddrLabelMessageBuilder, AddrLabelNewRequest, AddressDelRequest,
        AddressDumpRequest, AddressGetRequest, AddressHandle,
        AddressLookupRequest, AddressMessageBuilder, AddressNewRequest,
        AfstatsRequest, Error, Handle, LinkAmt, LinkBareudp, LinkBatAdv,
        LinkBond, LinkBondPort, LinkBridge, LinkBridgePort, LinkCan,
        LinkDelPropRequest, LinkDelRequest, LinkDsa, LinkDummy, LinkGeneve,
        LinkGetRequest, LinkGre, LinkGre6, LinkGtp, LinkHandle, LinkHsr,
        LinkIfb, LinkIp6Tnl, LinkIpIp, LinkIpVlan, LinkIpVtap, LinkIpoib,
        LinkMacSec, LinkMacVlan, LinkMacVtap, LinkMessageBuilder,
        LinkNetdevsim, LinkNetkit, LinkNewPropRequest, LinkNewRequest,
        LinkNlmon, LinkPfcp, LinkRmNet, LinkSetRequest, LinkSit, LinkTeam,
        LinkTun, LinkUnspec, LinkVcan, LinkVeth, LinkVirtWifi, LinkVlan,
        LinkVrf, LinkVti, LinkVti6, LinkVxcan, LinkVxlan, LinkWireguard,
        LinkWwan, LinkXfrm, MulticastGroup, NeighbourDelRequest,
        NeighbourDumpRequest, NeighbourGetRequest, NeighbourHandle,
        NeighbourLookupRequest, NeighbourMessageBuilder, NeighbourNewRequest,
        NetlinkMessageStream, QosMapping, RouteDelRequest, RouteDumpRequest,
        RouteHandle, RouteMessageBuilder, RouteNewRequest, RouteNextHopBuilder,
        RuleDelRequest, RuleDumpRequest, RuleGetRequest, RuleHandle,
        RuleMessageBuilder, RuleNewRequest,
    };
    #[cfg(not(target_os = "freebsd"))]
    use rtnetlink::{
        NetnsAssignNsidRequest, NetnsGetNsidRequest, NetnsHandle,
        NetworkNamespace, NsidAssignment, QDiscDelRequest, QDiscGetRequest,
        QDiscHandle, QDiscNewRequest, TcMessageBuilder, TcTarget,
        TrafficChainGetRequest, TrafficChainHandle, TrafficClassGetRequest,
        TrafficClassHandle, TrafficFilterDelRequest, TrafficFilterGetRequest,
        TrafficFilterHandle, TrafficFilterNewRequest,
    };
}

#[test]
fn handle_can_be_marked_for_kernel_dump_filtering() {
    // Custom socket users call this manually after enabling
    // NETLINK_GET_STRICT_CHK on the underlying socket.
    let _mark: fn(&mut rtnetlink::Handle) =
        rtnetlink::Handle::mark_has_kernel_dump_filter;
}

#[test]
fn replacement_is_selected_on_resource_handles() {
    use rtnetlink::{
        packet_route::{address::AddressMessage, neighbour::NeighbourMessage},
        AddressHandle, AddressNewRequest, NeighbourHandle, NeighbourNewRequest,
    };

    let _: fn(&AddressHandle, AddressMessage) -> AddressNewRequest =
        AddressHandle::replace;
    let _: fn(&NeighbourHandle, NeighbourMessage) -> NeighbourNewRequest =
        NeighbourHandle::replace;
}

#[test]
#[allow(clippy::type_complexity)]
fn from_socket_with_strict_check_accepts_custom_sockets() {
    // This function is available without the `tokio_socket` feature and
    // accepts any async socket implementation.
    #[allow(dead_code)]
    fn check_signature<S>()
    where
        S: rtnetlink::sys::AsyncSocket,
    {
        let _: fn(
            S,
        ) -> std::io::Result<(
            rtnetlink::proto::Connection<
                rtnetlink::packet_route::RouteNetlinkMessage,
                S,
            >,
            rtnetlink::Handle,
            rtnetlink::NetlinkMessageStream,
        )> = rtnetlink::from_socket_with_strict_check::<S>;
    }
}

#[test]
fn netlink_message_stream_is_send_and_unpin() {
    fn assert_send_unpin<T: Send + Unpin>() {}

    assert_send_unpin::<rtnetlink::NetlinkMessageStream>();
}

#[test]
fn namespace_error_variants_are_nameable() {
    use rtnetlink::Error;

    for (error, expected) in [
        (
            Error::NamespaceError("invalid name".to_string()),
            "Namespace error: invalid name",
        ),
        (
            Error::NamespaceIoError("open failed".to_string()),
            "Namespace I/O error: open failed",
        ),
        (
            Error::NamespaceThreadError("thread failed".to_string()),
            "Namespace thread error: thread failed",
        ),
    ] {
        match &error {
            Error::NamespaceError(_)
            | Error::NamespaceIoError(_)
            | Error::NamespaceThreadError(_) => {}
            other => panic!("unexpected error: {other:?}"),
        }
        assert_eq!(error.to_string(), expected);
    }
}

#[test]
fn link_name_arguments_accept_owned_strings() {
    use rtnetlink::{
        packet_route::link::NetkitMode, LinkBatAdv, LinkGre, LinkGre6,
        LinkMessageBuilder, LinkNetkit, LinkUnspec, LinkVeth, LinkVxcan,
    };

    let name = String::from("test0");
    let peer = String::from("test0-peer");

    let _ = LinkBatAdv::new(name.clone()).algo_name(name.clone());
    let _ = LinkGre::new_gretap(name.clone());
    let _ = LinkGre::new_erspan(name.clone());
    let _ = LinkGre6::new_gretap6(name.clone());
    let _ = LinkGre6::new_ip6erspan(name.clone());
    let _ = LinkMessageBuilder::<LinkVeth>::new(name.clone(), peer.clone())
        .peer(name.clone());
    let _ = LinkMessageBuilder::<LinkVxcan>::new(name.clone(), peer.clone())
        .peer(name.clone());
    let _ = LinkMessageBuilder::<LinkNetkit>::new(
        name.clone(),
        peer.clone(),
        NetkitMode::L3,
    )
    .peer(peer.clone());
    let _ = LinkUnspec::new_with_name(name);
}

#[cfg(not(target_os = "freebsd"))]
#[test]
fn namespace_name_arguments_accept_owned_strings() {
    use rtnetlink::NetworkNamespace;

    std::mem::drop(NetworkNamespace::add(String::from("test-ns")));
    std::mem::drop(NetworkNamespace::del(String::from("test-ns")));
}

#[test]
fn link_alt_ifname_accepts_borrowed_strings() {
    use rtnetlink::LinkUnspec;

    let alt_ifnames = vec!["alt0", "alt1"];
    let _ = LinkUnspec::new_with_ifindex(1)
        .alt_ifname(&alt_ifnames)
        .build();
}

#[test]
fn address_builder_accepts_common_attributes() {
    use std::net::IpAddr;

    use rtnetlink::{
        packet_route::address::{
            AddressAttribute, AddressCacheInfo, AddressProtocol,
        },
        AddressMessageBuilder,
    };

    let message = AddressMessageBuilder::<IpAddr>::new()
        .protocol(AddressProtocol::Other(42))
        .cache_info(AddressCacheInfo::default())
        .build();

    assert!(matches!(
        message.attributes.as_slice(),
        [
            AddressAttribute::Protocol(AddressProtocol::Other(42)),
            AddressAttribute::CacheInfo(_),
        ]
    ));
}

#[test]
fn rule_builder_accepts_runtime_addresses_and_common_attributes() {
    use std::net::{IpAddr, Ipv6Addr};

    use rtnetlink::{
        packet_route::{
            rule::{RulePortRange, RuleUidRange},
            AddressFamily, IpProtocol,
        },
        RuleMessageBuilder,
    };

    let address = Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1);
    let message = RuleMessageBuilder::<IpAddr>::new()
        .source_prefix(address.into(), 64)
        .destination_prefix(address.into(), 64)
        .ip_protocol(IpProtocol::Tcp)
        .source_port_range(RulePortRange::new(80, 8080))
        .destination_port_range(RulePortRange::new(443, 444))
        .uid_range(RuleUidRange::new(1000, 1999))
        .build();

    assert_eq!(message.header.family, AddressFamily::Inet6);
    assert_eq!(message.header.src_len, 64);
    assert_eq!(message.header.dst_len, 64);
}

#[test]
fn link_message_builders_are_clone() {
    use rtnetlink::{
        LinkAmt, LinkBareudp, LinkBatAdv, LinkBond, LinkBondPort, LinkBridge,
        LinkBridgePort, LinkCan, LinkDsa, LinkDummy, LinkGeneve, LinkGre,
        LinkGre6, LinkGtp, LinkHsr, LinkIfb, LinkIp6Tnl, LinkIpIp, LinkIpVlan,
        LinkIpVtap, LinkIpoib, LinkMacSec, LinkMacVlan, LinkMacVtap,
        LinkMessageBuilder, LinkNetdevsim, LinkNetkit, LinkNlmon, LinkPfcp,
        LinkRmNet, LinkSit, LinkTeam, LinkTun, LinkUnspec, LinkVcan, LinkVeth,
        LinkVirtWifi, LinkVlan, LinkVrf, LinkVti, LinkVti6, LinkVxcan,
        LinkVxlan, LinkWireguard, LinkWwan, LinkXfrm,
    };

    fn assert_clone<T: Clone>() {}

    macro_rules! assert_clone_builders {
        ($($marker:ty),* $(,)?) => {
            $(assert_clone::<LinkMessageBuilder<$marker>>();)*
        };
    }

    assert_clone_builders!(
        LinkAmt,
        LinkBareudp,
        LinkBatAdv,
        LinkBond,
        LinkBondPort,
        LinkBridge,
        LinkBridgePort,
        LinkCan,
        LinkDsa,
        LinkDummy,
        LinkGeneve,
        LinkGre,
        LinkGre6,
        LinkGtp,
        LinkHsr,
        LinkIfb,
        LinkIp6Tnl,
        LinkIpIp,
        LinkIpVlan,
        LinkIpVtap,
        LinkIpoib,
        LinkMacSec,
        LinkMacVlan,
        LinkMacVtap,
        LinkNetdevsim,
        LinkNetkit,
        LinkNlmon,
        LinkPfcp,
        LinkRmNet,
        LinkSit,
        LinkTeam,
        LinkTun,
        LinkUnspec,
        LinkVcan,
        LinkVeth,
        LinkVirtWifi,
        LinkVlan,
        LinkVrf,
        LinkVti,
        LinkVti6,
        LinkVxcan,
        LinkVxlan,
        LinkWireguard,
        LinkWwan,
        LinkXfrm,
    );

    #[cfg(any(
        target_os = "linux",
        target_os = "fuchsia",
        target_os = "android"
    ))]
    assert_clone::<LinkMessageBuilder<rtnetlink::LinkBridgeVlan>>();
}

fn rust_sources() -> Vec<(std::path::PathBuf, String)> {
    fn collect(dir: &std::path::Path, paths: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("read source directory") {
            let path = entry.expect("read source entry").path();
            if path.is_dir() {
                collect(&path, paths);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                paths.push(path);
            }
        }
    }

    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut paths = Vec::new();
    collect(&src, &mut paths);
    paths.sort();

    paths
        .into_iter()
        .map(|path| {
            let source = std::fs::read_to_string(&path).unwrap_or_else(|e| {
                panic!("failed to read {}: {e}", path.display())
            });
            (path, source)
        })
        .collect()
}

fn has_non_exhaustive_attribute(lines: &[&str], index: usize) -> bool {
    for line in lines[..index].iter().rev() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return false;
        }
        if trimmed == "#[non_exhaustive]" {
            return true;
        }
        if trimmed.starts_with("pub ")
            || trimmed.ends_with('}')
            || trimmed.ends_with(';')
        {
            return false;
        }
    }
    false
}

fn has_must_use_attribute(lines: &[&str], index: usize) -> bool {
    for line in lines[..index].iter().rev() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return false;
        }
        if trimmed == "#[must_use]" {
            return true;
        }
        if trimmed.starts_with("pub ")
            || trimmed.ends_with('}')
            || trimmed.ends_with(';')
        {
            return false;
        }
    }
    false
}

#[test]
fn public_requests_and_builders_are_must_use() {
    let mut missing = Vec::new();

    for (path, source) in rust_sources() {
        let lines: Vec<&str> = source.lines().collect();
        for (index, line) in lines.iter().enumerate() {
            let trimmed = line.trim();
            let Some(rest) = trimmed
                .strip_prefix("pub struct ")
                .or_else(|| trimmed.strip_prefix("pub enum "))
            else {
                continue;
            };
            let name = rest
                .split(|c: char| !c.is_alphanumeric() && c != '_')
                .next()
                .unwrap_or("");
            if !(name.ends_with("Request") || name.ends_with("Builder"))
                || has_must_use_attribute(&lines, index)
            {
                continue;
            }
            missing.push(format!("{}:{} `{name}`", path.display(), index + 1));
        }
    }

    assert!(
        missing.is_empty(),
        "public request and builder types must be `#[must_use]`: \
         {missing:#?}"
    );
}

#[test]
fn public_enums_are_non_exhaustive() {
    let mut missing = Vec::new();

    for (path, source) in rust_sources() {
        let lines: Vec<&str> = source.lines().collect();
        for (index, line) in lines.iter().enumerate() {
            let trimmed = line.trim();
            let Some(rest) = trimmed.strip_prefix("pub enum ") else {
                continue;
            };
            let name = rest
                .split(|c: char| !c.is_alphanumeric() && c != '_')
                .next()
                .unwrap_or("");
            if has_non_exhaustive_attribute(&lines, index) {
                continue;
            }
            missing.push(format!("{}:{} `{name}`", path.display(), index + 1));
        }
    }

    assert!(
        missing.is_empty(),
        "public enums must be `#[non_exhaustive]` or documented as \
         intentionally closed: {missing:#?}"
    );
}

#[test]
fn public_unit_structs_are_non_exhaustive() {
    let mut missing = Vec::new();

    for (path, source) in rust_sources() {
        let lines: Vec<&str> = source.lines().collect();
        for (index, line) in lines.iter().enumerate() {
            let trimmed = line.trim();
            let Some(name) = trimmed
                .strip_prefix("pub struct ")
                .and_then(|rest| rest.strip_suffix(';'))
            else {
                continue;
            };
            // Only unit structs (`pub struct Name;`); tuple structs keep
            // their fields private and cannot be built externally anyway.
            if name.is_empty()
                || !name.chars().all(|c| c.is_alphanumeric() || c == '_')
            {
                continue;
            }
            if has_non_exhaustive_attribute(&lines, index) {
                continue;
            }
            missing.push(format!(
                "{}:{} `{trimmed}`",
                path.display(),
                index + 1
            ));
        }
    }

    assert!(
        missing.is_empty(),
        "public unit structs must be `#[non_exhaustive]` so they can gain \
         builder state later: {missing:#?}"
    );
}

#[test]
fn internal_modules_are_not_exposed_as_pub_mod() {
    // Exposing an internal module would give its types a second, unstable
    // path such as `rtnetlink::link::LinkHandle`.
    let public_modules: Vec<&str> = include_str!("../src/lib.rs")
        .lines()
        .map(str::trim)
        .filter_map(|line| line.strip_prefix("pub mod "))
        .map(|module| module.trim_end_matches(';').trim())
        .collect();

    assert!(
        public_modules.is_empty(),
        "internal modules must stay private; re-export public items from the \
         crate root instead, found: {public_modules:?}"
    );
}
