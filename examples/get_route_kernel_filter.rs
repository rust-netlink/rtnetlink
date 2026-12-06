// SPDX-License-Identifier: MIT

use futures_util::stream::TryStreamExt;
use rtnetlink::{
    new_connection_with_strict_check, packet_route::AddressFamily,
};

/// Dump IPv4 routes on table 254 only
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (connection, handle, _) = new_connection_with_strict_check().unwrap();

    tokio::spawn(connection);

    println!("dumping routes for IPv4 in table 254");
    let mut routes = handle
        .route()
        .dump()
        .match_family(AddressFamily::Inet)
        .match_table(254)
        .execute();
    while let Some(route) = routes.try_next().await? {
        println!("{route:?}");
    }

    Ok(())
}
