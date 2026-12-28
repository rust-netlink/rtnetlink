// SPDX-License-Identifier: MIT

use futures_util::{
    future,
    stream::{Stream, StreamExt},
};
use netlink_packet_core::{NetlinkMessage, NetlinkPayload, NLM_F_DUMP_INTR};
use netlink_packet_route::RouteNetlinkMessage;

use crate::Error;

/// Check response headers and protocol termination messages.
///
/// Every reply header is checked for `NLM_F_DUMP_INTR`, including
/// `NLMSG_DONE`, because the kernel may set the flag only on the final
/// message. Overrun replies become [`Error::IncompleteDump`] and successful
/// `NLMSG_DONE` terminators are consumed so raw request streams keep ending
/// when a dump completes.
pub(crate) fn normalize_response_stream<S>(
    stream: S,
) -> impl Stream<Item = Result<NetlinkMessage<RouteNetlinkMessage>, Error>> + Send
where
    S: Stream<Item = Result<NetlinkMessage<RouteNetlinkMessage>, Error>> + Send,
{
    stream.filter_map(|reply| {
        let item = match reply {
            Err(err) => Some(Err(err)),
            Ok(message) => {
                let (header, payload) = message.into_parts();
                if header.flags & NLM_F_DUMP_INTR != 0 {
                    Some(Err(Error::IncompleteDump))
                } else if matches!(
                    &payload,
                    NetlinkPayload::Done(done)
                        if done.code.is_none_or(|code| code == 0)
                ) {
                    None
                } else if matches!(&payload, NetlinkPayload::Overrun(_)) {
                    Some(Err(Error::IncompleteDump))
                } else {
                    Some(Ok(NetlinkMessage::new(header, payload)))
                }
            }
        };
        future::ready(item)
    })
}

/// Check dump replies before they reach a request stream.
///
/// The returned stream yields only inner route-netlink messages. Successful
/// `NLMSG_DONE` terminators and no-op replies are consumed, while interrupted
/// headers, overruns, and kernel errors become stream errors.
pub(crate) fn parse_dump_stream<S>(
    stream: S,
) -> impl Stream<Item = Result<NetlinkMessage<RouteNetlinkMessage>, Error>> + Send
where
    S: Stream<Item = Result<NetlinkMessage<RouteNetlinkMessage>, Error>> + Send,
{
    normalize_response_stream(stream).filter_map(|reply| {
        let item = match reply {
            Err(err) => Some(Err(err)),
            Ok(message) => parse_dump_message(message),
        };
        future::ready(item)
    })
}

fn parse_dump_message(
    message: NetlinkMessage<RouteNetlinkMessage>,
) -> Option<Result<NetlinkMessage<RouteNetlinkMessage>, Error>> {
    let (header, payload) = message.into_parts();
    match payload {
        NetlinkPayload::InnerMessage(inner) => Some(Ok(NetlinkMessage::new(
            header,
            NetlinkPayload::InnerMessage(inner),
        ))),
        NetlinkPayload::Error(err) => Some(Err(Error::NetlinkError(err))),
        NetlinkPayload::Noop => None,
        payload => Some(Err(Error::UnexpectedMessage(NetlinkMessage::new(
            header, payload,
        )))),
    }
}

#[cfg(test)]
mod tests {
    use futures_util::stream::{self, StreamExt};
    use netlink_packet_core::{
        DoneMessage, NetlinkHeader, NetlinkMessage, NetlinkPayload,
        NLM_F_DUMP_INTR,
    };
    use netlink_packet_route::{route::RouteMessage, RouteNetlinkMessage};

    use super::parse_dump_stream;
    use crate::Error;

    type NetlinkMsg = NetlinkMessage<RouteNetlinkMessage>;

    fn inner_message() -> NetlinkMsg {
        NetlinkMessage::from(RouteNetlinkMessage::NewRoute(
            RouteMessage::default(),
        ))
    }

    fn done_message(code: Option<i32>) -> NetlinkMsg {
        let done = match code {
            Some(code) => DoneMessage::new(code),
            None => DoneMessage::empty(),
        };
        NetlinkMessage::new(
            NetlinkHeader::default(),
            NetlinkPayload::Done(done),
        )
    }

    async fn parse_replies(
        replies: Vec<NetlinkMsg>,
    ) -> Vec<Result<NetlinkMsg, Error>> {
        let replies: Vec<Result<NetlinkMsg, Error>> =
            replies.into_iter().map(Ok).collect();
        parse_dump_stream(stream::iter(replies)).collect().await
    }

    #[tokio::test]
    async fn data_replies_are_yielded_and_successful_done_is_skipped() {
        let replies = parse_replies(vec![
            inner_message(),
            done_message(Some(0)),
            done_message(None),
        ])
        .await;

        assert_eq!(replies.len(), 1);
        assert!(replies[0].is_ok());
    }

    #[tokio::test]
    async fn interrupted_data_reply_is_not_yielded() {
        let mut reply = inner_message();
        reply.header.flags |= NLM_F_DUMP_INTR;

        let replies = parse_replies(vec![reply]).await;

        assert_eq!(replies.len(), 1);
        assert!(matches!(replies[0], Err(Error::IncompleteDump)));
    }

    #[tokio::test]
    async fn interrupted_done_is_reported_after_data() {
        let mut done = done_message(Some(0));
        done.header.flags |= NLM_F_DUMP_INTR;

        let replies = parse_replies(vec![inner_message(), done]).await;

        assert_eq!(replies.len(), 2);
        assert!(replies[0].is_ok());
        assert!(matches!(replies[1], Err(Error::IncompleteDump)));
    }

    #[tokio::test]
    async fn overrun_is_reported_as_incomplete_dump() {
        let reply = NetlinkMessage::new(
            NetlinkHeader::default(),
            NetlinkPayload::Overrun(Vec::new()),
        );

        let replies = parse_replies(vec![reply]).await;

        assert_eq!(replies.len(), 1);
        assert!(matches!(replies[0], Err(Error::IncompleteDump)));
    }
}
