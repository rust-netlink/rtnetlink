// SPDX-License-Identifier: MIT

#![cfg(target_os = "linux")]

use std::{fs, process::Command};

use futures_util::stream::TryStreamExt;
use rtnetlink::{
    new_connection, new_connection_with_strict_check,
    packet_route::{
        link::InfoKind,
        route::{RouteAttribute, RouteMessage, RouteScope},
        AddressFamily,
    },
    Handle,
};

const NEXTHOP_COMPAT_MODE: &str = "/proc/sys/net/ipv4/nexthop_compat_mode";

fn run_ip(args: &[&str]) {
    let status = Command::new("ip")
        .args(args)
        .status()
        .unwrap_or_else(|err| panic!("failed to run ip {args:?}: {err}"));
    assert!(status.success(), "ip {args:?} failed with {status}");
}

struct NexthopRouteFixture {
    vrf_name: String,
    dummy_name: String,
    nexthop_id: u32,
    group_id: u32,
    table: u32,
    destination: String,
    group_destination: String,
    old_compat_mode: Option<String>,
}

impl NexthopRouteFixture {
    fn new() -> Self {
        let pid = std::process::id();
        let nexthop_id = 100_000 + (pid % 10_000) * 4;
        let fixture = Self {
            vrf_name: format!("rtnl-vrf-{pid}"),
            dummy_name: format!("rtnl-nh-{pid}"),
            nexthop_id,
            group_id: nexthop_id + 2,
            table: 10_000 + pid % 10_000,
            destination: format!(
                "198.18.{}.{}/32",
                (pid >> 8) & 0xff,
                pid & 0xff
            ),
            group_destination: format!(
                "198.19.{}.{}/32",
                (pid >> 8) & 0xff,
                pid & 0xff
            ),
            old_compat_mode: fs::read_to_string(NEXTHOP_COMPAT_MODE)
                .ok()
                .map(|value| value.trim().to_string()),
        };

        run_ip(&[
            "link",
            "add",
            &fixture.vrf_name,
            "type",
            "vrf",
            "table",
            &fixture.table.to_string(),
        ]);
        run_ip(&["link", "set", &fixture.vrf_name, "up"]);
        run_ip(&["link", "add", &fixture.dummy_name, "type", "dummy"]);
        run_ip(&["link", "set", &fixture.dummy_name, "up"]);
        run_ip(&[
            "link",
            "set",
            &fixture.dummy_name,
            "master",
            &fixture.vrf_name,
        ]);
        for id in [fixture.nexthop_id, fixture.nexthop_id + 1] {
            run_ip(&[
                "nexthop",
                "add",
                "id",
                &id.to_string(),
                "dev",
                &fixture.dummy_name,
            ]);
        }
        run_ip(&[
            "nexthop",
            "add",
            "id",
            &fixture.group_id.to_string(),
            "group",
            &format!("{}/{}", fixture.nexthop_id, fixture.nexthop_id + 1),
        ]);
        run_ip(&[
            "route",
            "add",
            "table",
            &fixture.table.to_string(),
            &fixture.destination,
            "nhid",
            &fixture.nexthop_id.to_string(),
        ]);
        run_ip(&[
            "route",
            "add",
            "table",
            &fixture.table.to_string(),
            &fixture.group_destination,
            "nhid",
            &fixture.group_id.to_string(),
        ]);

        fs::write(NEXTHOP_COMPAT_MODE, "0\n")
            .expect("failed to disable nexthop compatibility mode");
        fixture
    }
}

impl Drop for NexthopRouteFixture {
    fn drop(&mut self) {
        for destination in [&self.destination, &self.group_destination] {
            let _ = Command::new("ip")
                .args([
                    "route",
                    "del",
                    "table",
                    &self.table.to_string(),
                    destination,
                ])
                .status();
        }
        for id in [self.group_id, self.nexthop_id + 1, self.nexthop_id] {
            let _ = Command::new("ip")
                .args(["nexthop", "del", "id", &id.to_string()])
                .status();
        }
        let _ = Command::new("ip")
            .args(["link", "del", &self.dummy_name])
            .status();
        let _ = Command::new("ip")
            .args(["link", "del", &self.vrf_name])
            .status();
        if let Some(old_compat_mode) = &self.old_compat_mode {
            let _ =
                fs::write(NEXTHOP_COMPAT_MODE, format!("{old_compat_mode}\n"));
        }
    }
}

async fn first_address_ifindex(handle: &Handle) -> u32 {
    let mut addresses = handle.address().dump().execute();
    let address = addresses
        .try_next()
        .await
        .expect("address dump failed")
        .expect("address dump returned no addresses");
    address.header.index
}

async fn assert_link_lookup_filters(handle: Handle) {
    let links = handle
        .link()
        .dump()
        .match_name("lo")
        .execute()
        .try_collect::<Vec<_>>()
        .await
        .expect("filtered link lookup failed");
    let link = links.first().expect("loopback link was not returned");
    let ifindex = link.header.index;
    assert_eq!(links.len(), 1);

    let links = handle
        .link()
        .dump()
        .match_ifindex(ifindex)
        .execute()
        .try_collect::<Vec<_>>()
        .await
        .expect("filtered link lookup failed");
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].header.index, ifindex);

    // The exact RTM_GETLINK request must not carry dump-only kind or
    // master filters. Strict checking would reject them.
    let links = handle
        .link()
        .dump()
        .match_name("lo")
        .match_master(0)
        .execute()
        .try_collect::<Vec<_>>()
        .await
        .expect("link lookup failed");
    assert_eq!(links.len(), 1);

    let links = handle
        .link()
        .dump()
        .match_name("lo")
        .match_kind(InfoKind::Dummy)
        .execute()
        .try_collect::<Vec<_>>()
        .await
        .expect("kind-filtered link lookup failed");
    assert!(links.is_empty());

    let links = handle
        .link()
        .dump()
        .match_name("lo")
        .match_master(1)
        .execute()
        .try_collect::<Vec<_>>()
        .await
        .expect("master-filtered link lookup failed");
    assert!(links.is_empty());
}

async fn assert_address_filter(handle: Handle) {
    let ifindex = first_address_ifindex(&handle).await;
    let addresses = handle
        .address()
        .dump()
        .match_ifindex(ifindex)
        .execute()
        .try_collect::<Vec<_>>()
        .await
        .expect("filtered address dump failed");

    assert!(!addresses.is_empty());
    assert!(addresses
        .iter()
        .all(|address| address.header.index == ifindex));
}

async fn assert_route_scope_filter(handle: Handle) {
    const LOCAL_TABLE: u32 = 255;

    let all_routes = handle
        .route()
        .dump()
        .match_family(AddressFamily::Inet)
        .match_table(LOCAL_TABLE)
        .execute()
        .try_collect::<Vec<_>>()
        .await
        .expect("route dump failed");
    let expected = all_routes
        .iter()
        .filter(|route| route.header.scope == RouteScope::Host)
        .cloned()
        .collect::<Vec<_>>();
    assert!(!expected.is_empty());
    assert!(all_routes
        .iter()
        .any(|route| route.header.scope != RouteScope::Host));

    let routes = handle
        .route()
        .dump()
        .match_family(AddressFamily::Inet)
        .match_table(LOCAL_TABLE)
        .filter_scope(RouteScope::Host)
        .execute()
        .try_collect::<Vec<_>>()
        .await
        .expect("scope-filtered route dump failed");

    assert_eq!(routes, expected);
}

fn route_table(message: &RouteMessage) -> Option<u32> {
    message
        .attributes
        .iter()
        .rev()
        .find_map(|attribute| match attribute {
            RouteAttribute::Table(table) => Some(*table),
            _ => None,
        })
}

#[tokio::test]
async fn address_dump_filter_is_enforced_without_strict_check() {
    let (connection, handle, _) = new_connection().unwrap();
    tokio::spawn(connection);
    assert_address_filter(handle).await;
}

#[tokio::test]
async fn link_lookup_filters_are_enforced_without_strict_check() {
    let (connection, handle, _) = new_connection().unwrap();
    tokio::spawn(connection);
    assert_link_lookup_filters(handle).await;
}

#[tokio::test]
async fn link_lookup_filters_are_enforced_with_strict_check() {
    let (connection, handle, _) = new_connection_with_strict_check().unwrap();
    tokio::spawn(connection);
    assert_link_lookup_filters(handle).await;
}

#[tokio::test]
async fn address_dump_filter_is_enforced_with_strict_check() {
    let (connection, handle, _) = new_connection_with_strict_check().unwrap();
    tokio::spawn(connection);
    assert_address_filter(handle).await;
}

#[tokio::test]
async fn route_dump_scope_filter_is_enforced_without_strict_check() {
    let (connection, handle, _) = new_connection().unwrap();
    tokio::spawn(connection);
    assert_route_scope_filter(handle).await;
}

#[tokio::test]
async fn route_dump_scope_filter_is_enforced_with_strict_check() {
    let (connection, handle, _) = new_connection_with_strict_check().unwrap();
    tokio::spawn(connection);
    assert_route_scope_filter(handle).await;
}

#[tokio::test]
async fn route_dump_table_filter_is_enforced_without_strict_check() {
    const LOCAL_TABLE: u32 = 255;

    let (connection, handle, _) = new_connection().unwrap();
    tokio::spawn(connection);
    let routes = handle
        .route()
        .dump()
        .match_family(AddressFamily::Inet)
        .match_table(LOCAL_TABLE)
        .execute()
        .try_collect::<Vec<_>>()
        .await
        .expect("filtered route dump failed");

    assert!(!routes.is_empty());
    assert!(routes
        .iter()
        .all(|route| route_table(route) == Some(LOCAL_TABLE)));
}

#[tokio::test]
#[cfg_attr(not(feature = "test_as_root"), ignore)]
async fn route_dump_oif_filter_resolves_nexthop_id_without_strict_check() {
    let fixture = NexthopRouteFixture::new();

    let (connection, handle, _) = new_connection().unwrap();
    tokio::spawn(connection);
    let (strict_connection, strict_handle, _) =
        new_connection_with_strict_check().unwrap();
    tokio::spawn(strict_connection);

    let links = handle
        .link()
        .dump()
        .match_name(fixture.dummy_name.clone())
        .execute()
        .try_collect::<Vec<_>>()
        .await
        .expect("failed to look up dummy link");
    let dummy_ifindex = links
        .first()
        .expect("dummy link was not returned by the kernel")
        .header
        .index;

    let links = handle
        .link()
        .dump()
        .match_name(fixture.vrf_name.clone())
        .execute()
        .try_collect::<Vec<_>>()
        .await
        .expect("failed to look up VRF link");
    let vrf_ifindex = links
        .first()
        .expect("VRF link was not returned by the kernel")
        .header
        .index;

    for ifindex in [dummy_ifindex, vrf_ifindex] {
        let routes = handle
            .route()
            .dump()
            .match_family(AddressFamily::Inet)
            .match_table(fixture.table)
            .match_oif(ifindex)
            .execute()
            .try_collect::<Vec<_>>()
            .await
            .expect("filtered route dump failed");
        let strict_routes = strict_handle
            .route()
            .dump()
            .match_family(AddressFamily::Inet)
            .match_table(fixture.table)
            .match_oif(ifindex)
            .execute()
            .try_collect::<Vec<_>>()
            .await
            .expect("strict filtered route dump failed");

        assert_eq!(routes.len(), 2);
        assert_eq!(routes, strict_routes);
        assert!(routes.iter().any(|route| {
            route.attributes.iter().any(|attribute| {
                matches!(attribute, RouteAttribute::NhId(id) if *id == fixture.nexthop_id)
            })
        }));
        assert!(routes.iter().any(|route| {
            route.attributes.iter().any(|attribute| {
                matches!(attribute, RouteAttribute::NhId(id) if *id == fixture.group_id)
            })
        }));
    }

    let other_ifindex = if dummy_ifindex == 1 { 2 } else { 1 };
    let routes = handle
        .route()
        .dump()
        .match_family(AddressFamily::Inet)
        .match_table(fixture.table)
        .match_oif(other_ifindex)
        .execute()
        .try_collect::<Vec<_>>()
        .await
        .expect("filtered route dump failed");
    let strict_routes = strict_handle
        .route()
        .dump()
        .match_family(AddressFamily::Inet)
        .match_table(fixture.table)
        .match_oif(other_ifindex)
        .execute()
        .try_collect::<Vec<_>>()
        .await
        .expect("strict filtered route dump failed");

    assert!(routes.is_empty());
    assert_eq!(routes, strict_routes);
}
