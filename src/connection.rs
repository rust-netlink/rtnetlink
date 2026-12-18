// SPDX-License-Identifier: MIT

use std::{
    io,
    pin::Pin,
    task::{Context, Poll},
};

use futures_util::stream::{FusedStream, Stream};
use netlink_packet_core::NetlinkMessage;
use netlink_packet_route::RouteNetlinkMessage;
use netlink_proto::{
    sys::{AsyncSocket, SocketAddr},
    Connection, NetlinkUnsolicitedStream,
};

use crate::{Handle, MulticastGroup};

const NETLINK_ROUTE: i32 = 0;

type ReceivedMessage = (NetlinkMessage<RouteNetlinkMessage>, SocketAddr);

/// A stream of unsolicited messages received from a netlink connection.
///
/// This type hides the underlying channel implementation so that `rtnetlink`
/// can change it without breaking the public API.
#[derive(Debug)]
pub struct NetlinkMessageStream {
    inner: NetlinkUnsolicitedStream<RouteNetlinkMessage>,
}

impl NetlinkMessageStream {
    fn new(inner: NetlinkUnsolicitedStream<RouteNetlinkMessage>) -> Self {
        Self { inner }
    }

    /// Closes the receiving half of the stream.
    ///
    /// Messages that are already queued can still be read until the stream is
    /// drained; any message sent afterwards is dropped.
    pub fn close(&mut self) {
        self.inner.close();
    }
}

impl Stream for NetlinkMessageStream {
    type Item = ReceivedMessage;

    fn poll_next(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Self::Item>> {
        match Pin::new(&mut self.inner).poll_next(cx) {
            Poll::Ready(Some(Ok(item))) => Poll::Ready(Some(item)),
            // The terminal connection error is exposed through
            // `Handle::closed()` rather than through this stream.
            Poll::Ready(Some(Err(err))) => {
                log::debug!("unsolicited netlink stream terminated: {err}");
                Poll::Ready(None)
            }
            Poll::Ready(None) => Poll::Ready(None),
            Poll::Pending => Poll::Pending,
        }
    }
}

impl FusedStream for NetlinkMessageStream {
    fn is_terminated(&self) -> bool {
        self.inner.is_terminated()
    }
}

/// Create a new route netlink connection without `NETLINK_GET_STRICT_CHK`.
///
/// Route and address dump requests apply their `match_*` filters in
/// userspace in `execute()`. Link dumps send master and kind filters to the
/// kernel; link name and interface-index selectors perform an exact lookup and
/// check any combined master or kind filters in userspace. Neighbour and rule
/// dump requests rely on kernel-side filtering and have no userspace fallback;
/// their filters are passed to the kernel even when strict checking is
/// disabled. Use
/// [`new_connection_with_strict_check()`] when kernel-side route and address
/// dump filtering or strict request validation is desired. Route dump
/// criteria not exposed by [`crate::RouteDumpRequest`], such as scope,
/// destination, source, and TOS, must be filtered by the caller.
///
/// Extended ACK reporting (`NETLINK_EXT_ACK`) is enabled on a best-effort
/// basis. On kernels that support it, errors returned by the handle include
/// the kernel's human-readable error message, such as why a request attribute
/// was rejected. Connection creation still succeeds on kernels without
/// extended ACK support.
#[cfg(any(feature = "tokio_socket", feature = "async_io_socket"))]
#[allow(clippy::type_complexity)]
pub fn new_connection() -> io::Result<(
    Connection<RouteNetlinkMessage>,
    Handle,
    NetlinkMessageStream,
)> {
    new_connection_with_socket()
}

/// Same as [`new_connection()`] but with `NETLINK_GET_STRICT_CHK` enabled,
/// making the kernel reject unsupported attributes of route requests instead
/// of silently ignoring them, like `rtnl_set_strict_dump()` of iproute2.
/// Route and address dump requests created from the returned handle use
/// kernel-side filtering instead of the userspace fallback. In strict mode
/// every selector set through [`crate::RouteDumpRequest`] is applied by the
/// kernel and `execute()` performs no userspace post-filtering. Criteria the
/// kernel cannot use as route dump filters, such as scope, destination, source,
/// and TOS, are not exposed by [`crate::RouteDumpRequest`] and remain the
/// caller's responsibility. Link master and kind dump filters are already
/// applied by the kernel; name and interface index selectors use exact lookups.
/// Neighbour and rule dump requests already rely on kernel-side filtering.
///
/// The handle records this configuration. Do not disable
/// `NETLINK_GET_STRICT_CHK` on the underlying socket after this function
/// returns; doing so bypasses the handle's knowledge and makes filtered dumps
/// return unfiltered results.
///
/// Like [`new_connection()`], extended ACK reporting (`NETLINK_EXT_ACK`) is
/// enabled on a best-effort basis.
///
/// # Custom sockets
///
/// This function is available when either the `tokio_socket` or
/// `async_io_socket` feature (or its `smol_socket` alias) is enabled. When
/// both are enabled, the Tokio socket is used. Callers that already have a
/// socket should use [`from_socket_with_strict_check()`]. Callers using
/// [`new_connection_with_socket()`] with a custom socket can get the same
/// behavior manually:
///
/// 1. Enable `NETLINK_GET_STRICT_CHK` on the underlying socket (accessible
///    through `connection.socket_ref().socket_ref()`) with
///    `set_netlink_strict_chk(true)`.
/// 2. Call [`Handle::mark_has_kernel_dump_filter()`] on the handle returned by
///    the constructor.
///
/// As with this function, `NETLINK_GET_STRICT_CHK` must remain enabled after
/// the handle is marked. Without the mark, route and address dump requests
/// apply their `match_*` filters in userspace even when strict checking is
/// enabled. Link name and interface-index selectors always use exact lookups;
/// neighbour and rule dumps are unaffected because they have no userspace
/// fallback.
#[cfg(any(feature = "tokio_socket", feature = "async_io_socket"))]
#[allow(clippy::type_complexity)]
pub fn new_connection_with_strict_check() -> io::Result<(
    Connection<RouteNetlinkMessage>,
    Handle,
    NetlinkMessageStream,
)> {
    let (conn, mut handle, messages): (
        Connection<RouteNetlinkMessage>,
        Handle,
        NetlinkMessageStream,
    ) = new_connection_with_socket()?;
    enable_strict_check(&conn, &mut handle)?;
    Ok((conn, handle, messages))
}

/// Equal to `ip monitor` command
#[cfg(any(feature = "tokio_socket", feature = "async_io_socket"))]
#[allow(clippy::type_complexity)]
pub fn new_multicast_connection(
    groups: &[MulticastGroup],
) -> io::Result<(
    Connection<RouteNetlinkMessage>,
    Handle,
    NetlinkMessageStream,
)> {
    new_multicast_connection_with_socket(groups)
}

#[allow(clippy::type_complexity)]
pub fn new_connection_with_socket<S>() -> io::Result<(
    Connection<RouteNetlinkMessage, S>,
    Handle,
    NetlinkMessageStream,
)>
where
    S: AsyncSocket,
{
    let (conn, handle, messages) =
        netlink_proto::new_connection_with_socket(NETLINK_ROUTE)
            .map_err(io::Error::other)?;
    try_enable_ext_ack(&conn);
    Ok((
        conn,
        Handle::new(handle),
        NetlinkMessageStream::new(messages),
    ))
}

/// Equal to `ip monitor` command
#[allow(clippy::type_complexity)]
pub fn new_multicast_connection_with_socket<S>(
    groups: &[MulticastGroup],
) -> io::Result<(
    Connection<RouteNetlinkMessage, S>,
    Handle,
    NetlinkMessageStream,
)>
where
    S: AsyncSocket,
{
    let (conn, handle, messages) = netlink_proto::new_connection_with_socket::<
        RouteNetlinkMessage,
        S,
    >(NETLINK_ROUTE)
    .map_err(io::Error::other)?;
    try_enable_ext_ack(&conn);
    let mut all_groups: u32 = 0;
    for group in groups.iter().filter(|g| !g.need_via_add_membership()) {
        all_groups |= 1 << (*group as u32 - 1);
    }

    let addr = SocketAddr::new(0, all_groups);
    conn.socket_ref().socket_ref().bind(&addr)?;

    for group in groups.iter().filter(|g| g.need_via_add_membership()) {
        conn.socket_ref()
            .socket_ref()
            .add_membership(*group as u32)?;
    }

    Ok((
        conn,
        Handle::new(handle),
        NetlinkMessageStream::new(messages),
    ))
}

/// Create a route netlink connection from an existing socket without enabling
/// `NETLINK_GET_STRICT_CHK`.
///
/// Extended ACK reporting (`NETLINK_EXT_ACK`) is enabled on the supplied
/// socket on a best-effort basis, so errors include the kernel's
/// human-readable message when it is available. This does not fail if the
/// kernel does not support the socket option.
///
/// Use [`from_socket_with_strict_check()`] to enable strict checking and mark
/// the handle for kernel-side route and address dump filtering.
#[allow(clippy::type_complexity)]
pub fn from_socket<S>(
    socket: S,
) -> (
    Connection<RouteNetlinkMessage, S>,
    Handle,
    NetlinkMessageStream,
)
where
    S: AsyncSocket,
{
    let (conn, handle, messages) = netlink_proto::from_socket(socket);
    try_enable_ext_ack(&conn);
    (
        conn,
        Handle::new(handle),
        NetlinkMessageStream::new(messages),
    )
}

/// Create a new route netlink connection from an existing socket with
/// `NETLINK_GET_STRICT_CHK` enabled.
///
/// This is the counterpart to `new_connection_with_strict_check()` for
/// callers that already have a socket. It enables strict checking on the
/// supplied socket and marks the returned handle so route and address dump
/// requests use kernel-side filtering. Extended ACK reporting
/// (`NETLINK_EXT_ACK`) is enabled on the supplied socket on a best-effort
/// basis, just like with [`from_socket()`]. In strict mode every selector set
/// through [`crate::RouteDumpRequest`] is applied by the kernel and `execute()`
/// performs no userspace post-filtering. Criteria the kernel cannot use as
/// route dump filters, such as scope, destination, source, and TOS, are not
/// exposed by [`crate::RouteDumpRequest`] and remain the caller's
/// responsibility. Link name and interface-index selectors use exact lookups,
/// while link, neighbour, and rule dump filters otherwise rely on kernel-side
/// filtering.
///
/// The handle records this configuration. Do not disable
/// `NETLINK_GET_STRICT_CHK` on the underlying socket after this function
/// returns; doing so bypasses the handle's knowledge and makes filtered dumps
/// return unfiltered results.
///
/// # Errors
///
/// Returns an error if `NETLINK_GET_STRICT_CHK` cannot be enabled on the
/// supplied socket.
#[allow(clippy::type_complexity)]
pub fn from_socket_with_strict_check<S>(
    socket: S,
) -> io::Result<(
    Connection<RouteNetlinkMessage, S>,
    Handle,
    NetlinkMessageStream,
)>
where
    S: AsyncSocket,
{
    let (conn, mut handle, messages) = from_socket(socket);
    enable_strict_check(&conn, &mut handle)?;
    Ok((conn, handle, messages))
}

fn try_enable_ext_ack<S>(conn: &Connection<RouteNetlinkMessage, S>)
where
    S: AsyncSocket,
{
    // Extended ACK reporting makes the kernel append a human-readable error
    // message and details about the offending attribute to `NLMSG_ERROR`
    // replies. It is a diagnostic aid only: kernels before Linux 4.12 and
    // other netlink implementations may reject the socket option, so
    // connection setup must still succeed without it.
    if let Err(err) = conn.set_ext_ack(true) {
        log::debug!("failed to enable NETLINK_EXT_ACK: {err}");
    }
}

fn enable_strict_check<S>(
    conn: &Connection<RouteNetlinkMessage, S>,
    handle: &mut Handle,
) -> io::Result<()>
where
    S: AsyncSocket,
{
    conn.socket_ref()
        .socket_ref()
        .set_netlink_strict_chk(true)?;
    handle.mark_has_kernel_dump_filter();
    Ok(())
}

#[cfg(all(test, feature = "tokio_socket", target_os = "linux"))]
mod tests {
    use netlink_packet_route::RouteNetlinkMessage;
    use netlink_proto::{sys::AsyncSocket, Connection};

    use super::{
        from_socket, from_socket_with_strict_check, new_connection,
        new_connection_with_socket, new_connection_with_strict_check, Handle,
        NetlinkMessageStream, NETLINK_ROUTE,
    };

    #[tokio::test]
    async fn strict_connection_marks_kernel_dump_filtering() {
        let (_connection, handle, _) =
            new_connection_with_strict_check().unwrap();
        assert!(handle.has_kernel_dump_filter());

        let (_connection, handle, _) = new_connection().unwrap();
        assert!(!handle.has_kernel_dump_filter());
    }

    #[tokio::test]
    async fn connection_constructors_enable_extended_ack() {
        // Extended ACK is best effort. Skip the check when the running kernel
        // or netlink implementation does not support the socket option.
        if <netlink_proto::sys::TokioSocket as AsyncSocket>::new(NETLINK_ROUTE)
            .unwrap()
            .socket_ref()
            .set_ext_ack(true)
            .is_err()
        {
            return;
        }

        let (connection, _handle, _) = new_connection().unwrap();
        assert!(connection.get_ext_ack().unwrap());

        let socket = <netlink_proto::sys::TokioSocket as AsyncSocket>::new(
            NETLINK_ROUTE,
        )
        .unwrap();
        let (connection, _handle, _) = from_socket(socket);
        assert!(connection.get_ext_ack().unwrap());
    }

    #[tokio::test]
    async fn from_socket_with_strict_check_marks_kernel_dump_filtering() {
        let socket = <netlink_proto::sys::TokioSocket as AsyncSocket>::new(
            NETLINK_ROUTE,
        )
        .unwrap();
        let (_connection, handle, _) =
            from_socket_with_strict_check(socket).unwrap();
        assert!(handle.has_kernel_dump_filter());
    }

    #[tokio::test]
    async fn custom_socket_can_use_kernel_dump_filtering() {
        let (connection, mut handle, _): (
            Connection<RouteNetlinkMessage>,
            Handle,
            NetlinkMessageStream,
        ) = new_connection_with_socket().unwrap();
        connection
            .socket_ref()
            .socket_ref()
            .set_netlink_strict_chk(true)
            .unwrap();
        handle.mark_has_kernel_dump_filter();
        assert!(handle.has_kernel_dump_filter());
    }
}
