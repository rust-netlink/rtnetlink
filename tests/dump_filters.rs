// SPDX-License-Identifier: MIT

#![cfg(target_os = "linux")]

use futures_util::stream::TryStreamExt;
use rtnetlink::{
    new_connection, new_connection_with_strict_check,
    packet_route::{
        route::{RouteAttribute, RouteMessage},
        AddressFamily,
    },
    Handle,
};

async fn first_address_ifindex(handle: &Handle) -> u32 {
    let mut addresses = handle.address().dump().execute();
    let address = addresses
        .try_next()
        .await
        .expect("address dump failed")
        .expect("address dump returned no addresses");
    address.header.index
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
async fn address_dump_filter_is_enforced_with_strict_check() {
    let (connection, handle, _) = new_connection_with_strict_check().unwrap();
    tokio::spawn(connection);
    assert_address_filter(handle).await;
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
