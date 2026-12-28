// SPDX-License-Identifier: MIT

#![cfg(target_os = "linux")]

use std::{
    collections::VecDeque,
    io,
    sync::Mutex,
    task::{Context, Poll},
};

use futures_util::StreamExt;
use rtnetlink::{
    packet_core::{
        DoneMessage, Emitable, NetlinkHeader, NetlinkMessage, NetlinkPayload,
        NLM_F_DUMP_INTR, NLM_F_MULTIPART,
    },
    packet_route::{address::AddressMessage, RouteNetlinkMessage},
    sys::{AsyncSocket, Socket, SocketAddr},
    Error,
};

type NetlinkMsg = NetlinkMessage<RouteNetlinkMessage>;

struct FakeSocket {
    inner: Socket,
    replies: Mutex<Vec<NetlinkMsg>>,
    incoming: Mutex<VecDeque<Vec<u8>>>,
}

impl FakeSocket {
    fn new(replies: Vec<NetlinkMsg>) -> Self {
        Self {
            inner: Socket::new(0).unwrap(),
            replies: Mutex::new(replies),
            incoming: Mutex::default(),
        }
    }
}

impl AsyncSocket for FakeSocket {
    fn socket_ref(&self) -> &Socket {
        &self.inner
    }

    fn from_socket(socket: Socket) -> io::Result<Self> {
        Ok(Self {
            inner: socket,
            replies: Mutex::default(),
            incoming: Mutex::default(),
        })
    }

    fn poll_send(
        &self,
        _cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        Poll::Ready(Ok(buf.len()))
    }

    fn poll_send_to(
        &self,
        cx: &mut Context<'_>,
        buf: &[u8],
        _addr: &SocketAddr,
    ) -> Poll<io::Result<usize>> {
        let sequence = u32::from_ne_bytes(buf[8..12].try_into().unwrap());
        for mut reply in self.replies.lock().unwrap().drain(..) {
            reply.header.sequence_number = sequence;
            let mut datagram = Vec::new();
            reply.emit(&mut datagram).unwrap();
            self.incoming.lock().unwrap().push_back(datagram);
        }
        cx.waker().wake_by_ref();
        Poll::Ready(Ok(buf.len()))
    }

    fn poll_recv(
        &self,
        _cx: &mut Context<'_>,
        _buf: &mut [u8],
    ) -> Poll<io::Result<usize>> {
        Poll::Pending
    }

    fn poll_recv_from(
        &self,
        _cx: &mut Context<'_>,
        buf: &mut [u8],
    ) -> Poll<io::Result<(usize, SocketAddr)>> {
        let Some(datagram) = self.incoming.lock().unwrap().pop_front() else {
            return Poll::Pending;
        };
        buf[..datagram.len()].copy_from_slice(&datagram);
        Poll::Ready(Ok((datagram.len(), SocketAddr::new(0, 0))))
    }

    fn poll_recv_from_full(
        &self,
        _cx: &mut Context<'_>,
    ) -> Poll<io::Result<(Vec<u8>, SocketAddr)>> {
        Poll::Pending
    }
}

fn inner_address_message() -> NetlinkMsg {
    let mut message = NetlinkMessage::from(RouteNetlinkMessage::NewAddress(
        AddressMessage::default(),
    ));
    message.header.flags = NLM_F_MULTIPART;
    message
}

fn done_message() -> NetlinkMsg {
    let mut message = NetlinkMessage::new(
        NetlinkHeader::default(),
        NetlinkPayload::Done(DoneMessage::empty()),
    );
    message.header.flags = NLM_F_MULTIPART;
    message
}

async fn address_dump(
    replies: Vec<NetlinkMsg>,
) -> Vec<Result<AddressMessage, Error>> {
    let (connection, handle, _messages) =
        rtnetlink::from_socket(FakeSocket::new(replies));
    tokio::spawn(connection);
    handle.address().dump().execute().collect().await
}

#[tokio::test]
async fn interrupted_done_is_reported_after_data_reply() {
    let mut done = done_message();
    done.header.flags |= NLM_F_DUMP_INTR;

    let replies = address_dump(vec![inner_address_message(), done]).await;

    assert_eq!(replies.len(), 2);
    assert!(replies[0].is_ok());
    assert!(matches!(replies[1], Err(Error::IncompleteDump)));
}

#[tokio::test]
async fn interrupted_data_reply_is_not_yielded() {
    let mut data = inner_address_message();
    data.header.flags |= NLM_F_DUMP_INTR;

    let replies = address_dump(vec![data, done_message()]).await;

    assert_eq!(replies.len(), 1);
    assert!(matches!(replies[0], Err(Error::IncompleteDump)));
}

#[tokio::test]
async fn overrun_is_reported_as_incomplete_dump() {
    let overrun = NetlinkMessage::new(
        NetlinkHeader::default(),
        NetlinkPayload::Overrun(Vec::new()),
    );

    let replies = address_dump(vec![overrun]).await;

    assert_eq!(replies.len(), 1);
    assert!(matches!(replies[0], Err(Error::IncompleteDump)));
}
