// SPDX-License-Identifier: MIT

#![cfg(target_os = "linux")]

use futures_util::stream::TryStreamExt;
use rtnetlink::{new_connection, packet_route::AddressFamily};

#[tokio::test]
async fn rule_dump_returns_ipv4_rules() {
    let (connection, handle, _) = new_connection().unwrap();
    tokio::spawn(connection);

    let rules = handle
        .rule()
        .dump()
        .match_family(AddressFamily::Inet)
        .execute()
        .try_collect::<Vec<_>>()
        .await
        .expect("rule dump failed");

    assert!(!rules.is_empty());
    assert!(rules
        .iter()
        .all(|rule| rule.header.family == AddressFamily::Inet));
}
