// SPDX-License-Identifier: MIT

use futures_util::stream::TryStreamExt;
use netlink_packet_route::AddressFamily;
use rtnetlink::{new_connection, Error, Handle};

#[tokio::main]
async fn main() -> Result<(), ()> {
    let (connection, handle, _) = new_connection().unwrap();
    tokio::spawn(connection);

    println!("dumping rules for IPv4");
    if let Err(e) = dump_rules(handle.clone(), AddressFamily::Inet).await {
        eprintln!("{e}");
    }
    println!();

    println!("dumping rules for IPv6");
    if let Err(e) = dump_rules(handle.clone(), AddressFamily::Inet6).await {
        eprintln!("{e}");
    }
    println!();

    Ok(())
}

async fn dump_rules(
    handle: Handle,
    family: AddressFamily,
) -> Result<(), Error> {
    let mut rules = handle.rule().dump().match_family(family).execute();
    while let Some(rule) = rules.try_next().await? {
        println!("{rule:?}");
    }
    Ok(())
}
