// SPDX-License-Identifier: MIT

use futures_util::stream::TryStreamExt;
use rtnetlink::{
    new_connection,
    packet_route::{
        route::{RouteProtocol, RouteType},
        AddressFamily,
    },
    sys::AsyncSocket,
};

/// Dump IPv4 routes on table 254 only
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (connection, handle, _) = new_connection().unwrap();

    connection
        .socket_ref()
        .socket_ref()
        .set_netlink_get_strict_chk(true)?;

    tokio::spawn(connection);

    println!("dumping routes for IPv4 in table 254");
    let mut routes = handle
        .route()
        .dump()
        .match_family(AddressFamily::Inet)
        .match_table(254)
        .match_protocol(RouteProtocol::Unspec)
        .match_kind(RouteType::Unspec)
        .execute();
    while let Some(route) = routes.try_next().await? {
        println!("{route:?}");
    }

    Ok(())
}
