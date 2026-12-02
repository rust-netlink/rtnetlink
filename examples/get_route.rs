// SPDX-License-Identifier: MIT

use std::net::{Ipv4Addr, Ipv6Addr};

use futures_util::stream::TryStreamExt;
use netlink_packet_route::AddressFamily;
use rtnetlink::{new_connection, Error, Handle, RouteMessageBuilder};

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
    let route = match family {
        AddressFamily::Inet => RouteMessageBuilder::<Ipv4Addr>::new().build(),
        AddressFamily::Inet6 => RouteMessageBuilder::<Ipv6Addr>::new().build(),
        family => {
            unreachable!("unsupported example address family: {family:?}")
        }
    };
    let mut routes = handle.route().get(route).execute();
    while let Some(route) = routes.try_next().await? {
        println!("{route:?}");
    }
    Ok(())
}
