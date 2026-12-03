// SPDX-License-Identifier: MIT

use futures_util::stream::TryStreamExt;
use netlink_packet_route::AddressFamily;
use rtnetlink::{new_connection, Error, Handle};

#[tokio::main]
async fn main() -> Result<(), ()> {
    let (connection, handle, _) = new_connection().unwrap();
    tokio::spawn(connection);

    println!("dumping routes for IPv4");
    if let Err(e) = dump_routes(handle.clone(), AddressFamily::Inet).await {
        eprintln!("{e}");
    }
    println!();

    println!("dumping routes for IPv6");
    if let Err(e) = dump_routes(handle.clone(), AddressFamily::Inet6).await {
        eprintln!("{e}");
    }
    println!();

    Ok(())
}

async fn dump_routes(
    handle: Handle,
    family: AddressFamily,
) -> Result<(), Error> {
    let mut routes = handle.route().dump().match_family(family).execute();
    while let Some(route) = routes.try_next().await? {
        println!("{route:?}");
    }
    Ok(())
}
