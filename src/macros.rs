// SPDX-License-Identifier: MIT

#[macro_export]
macro_rules! try_rtnl {
    ($msg: expr, $message_type:path) => {{
        use $crate::{
            packet_core::{NetlinkMessage, NetlinkPayload, NLM_F_DUMP_INTR},
            packet_route::RouteNetlinkMessage,
            Error,
        };

        let msg = $msg?;
        let (header, payload) = msg.into_parts();
        if header.flags & NLM_F_DUMP_INTR != 0 {
            return Err(Error::IncompleteDump);
        }
        match payload {
            NetlinkPayload::InnerMessage($message_type(msg)) => msg,
            NetlinkPayload::Error(err) => return Err(Error::NetlinkError(err)),
            NetlinkPayload::Overrun(_) => return Err(Error::IncompleteDump),
            _ => {
                return Err(Error::UnexpectedMessage(NetlinkMessage::new(
                    header, payload,
                )))
            }
        }
    }};
}

#[macro_export]
macro_rules! try_nl {
    ($msg: expr) => {{
        use $crate::{packet_core::NetlinkPayload, Error};
        let message = $msg?;
        if let NetlinkPayload::Error(err) = message.payload {
            return Err(Error::NetlinkError(err));
        }
    }};
}

#[cfg(test)]
mod tests {
    use netlink_packet_core::{
        NetlinkHeader, NetlinkMessage, NetlinkPayload, NLM_F_DUMP_INTR,
    };
    use netlink_packet_route::{route::RouteMessage, RouteNetlinkMessage};

    use crate::Error;

    #[test]
    fn try_rtnl_rejects_interrupted_reply() {
        let mut message = NetlinkMessage::from(RouteNetlinkMessage::NewRoute(
            RouteMessage::default(),
        ));
        message.header.flags |= NLM_F_DUMP_INTR;

        let result: Result<RouteMessage, Error> = (|| {
            Ok(crate::try_rtnl!(
                Ok::<_, Error>(message),
                RouteNetlinkMessage::NewRoute
            ))
        })();

        assert!(matches!(result, Err(Error::IncompleteDump)));
    }

    #[test]
    fn try_rtnl_reports_overrun_as_incomplete_dump() {
        let message = NetlinkMessage::new(
            NetlinkHeader::default(),
            NetlinkPayload::Overrun(Vec::new()),
        );

        let result: Result<RouteMessage, Error> = (|| {
            Ok(crate::try_rtnl!(
                Ok::<_, Error>(message),
                RouteNetlinkMessage::NewRoute
            ))
        })();

        assert!(matches!(result, Err(Error::IncompleteDump)));
    }
}
