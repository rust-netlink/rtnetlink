# Rust crate for rtnetlink protocol

This crate provides methods to manipulate networking resources (links,
addresses, arp tables, route tables) via the [netlink route protocol][1].

Rust crate document could be found at [docs.rs][2].

## IPv6 statistics wire layout

Linux 6.15 reordered the `IPSTATS_MIB_*` entries used by
`IFLA_INET6_STATS`. The payload size and leading `IPSTATS_MIB_MAX` count did
not change, so received netlink packets cannot identify the layout.

Enable the opt-in `pre-6.15` feature when parsing or emitting IPv6 interface
statistics through this crate's re-exported `packet_route` types for a kernel
older than Linux 6.15. This forwards to `netlink-packet-route`'s `pre-6.15`
feature. Leave it disabled for Linux 6.15 and newer kernels. Vendor kernels
that backport or revert the UAPI change must follow the kernel's actual wire
layout. The feature is not part of the default features.

Cargo unifies features across a dependency graph, while this feature changes
wire semantics. Enable it in the final application, not in a library that
must support both layouts. For mixed-version or captured-packet processing,
use separate builds with the appropriate feature setting.

[1]: https://www.man7.org/linux/man-pages/man7/rtnetlink.7.html
[2]: https://docs.rs/rtnetlink
