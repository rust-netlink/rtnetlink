// SPDX-License-Identifier: MIT

use futures_util::{
    future::{self, Either},
    stream::{Stream, StreamExt},
    FutureExt,
};
use netlink_packet_core::{NetlinkMessage, NLM_F_DUMP, NLM_F_REQUEST};
use netlink_packet_route::{
    tc::{TcHandle, TcMessage},
    RouteNetlinkMessage,
};

use super::target::{set_chain, set_parent, TcTarget};
use crate::{try_rtnl, Error, Handle};

#[derive(Debug, Clone)]
#[must_use]
pub struct QDiscDumpRequest {
    handle: Handle,
    message: TcMessage,
}

impl QDiscDumpRequest {
    pub(crate) fn new(handle: Handle) -> Self {
        QDiscDumpRequest {
            handle,
            message: TcMessage::default(),
        }
    }

    /// Return a mutable reference to the request message.
    pub fn message_mut(&mut self) -> &mut TcMessage {
        &mut self.message
    }

    /// Execute the request
    pub fn execute(
        self,
    ) -> impl Stream<Item = Result<TcMessage, Error>> + Send {
        let QDiscDumpRequest {
            mut handle,
            message,
        } = self;

        let mut req =
            NetlinkMessage::from(RouteNetlinkMessage::GetQdisc(message));
        req.header.flags = NLM_F_REQUEST | NLM_F_DUMP;

        match handle.request(req) {
            Ok(response) => Either::Left(response.map(move |msg| {
                Ok(try_rtnl!(msg, RouteNetlinkMessage::NewQdisc))
            })),
            Err(e) => {
                Either::Right(future::err::<TcMessage, Error>(e).into_stream())
            }
        }
    }

    /// Set the target of the request.
    ///
    /// `TcTarget::Block` is only valid for filter and chain requests.
    pub fn target(mut self, target: TcTarget) -> Self {
        target.apply(&mut self.message);
        self
    }

    /// Restrict the dump to the given interface index.
    pub fn dev(self, ifindex: u32) -> Self {
        self.target(TcTarget::Dev(ifindex))
    }

    /// Set parent to root.
    pub fn root(mut self) -> Self {
        set_parent(&mut self.message, TcHandle::ROOT);
        self
    }

    /// Set the parent.
    pub fn parent(mut self, parent: u32) -> Self {
        set_parent(&mut self.message, parent.into());
        self
    }

    /// Set parent to the ingress qdisc.
    pub fn parent_ingress(mut self) -> Self {
        set_parent(&mut self.message, TcHandle::INGRESS);
        self
    }
}

#[derive(Debug, Clone)]
#[must_use]
pub struct TrafficClassDumpRequest {
    handle: Handle,
    message: TcMessage,
}

impl TrafficClassDumpRequest {
    pub(crate) fn new(handle: Handle) -> Self {
        TrafficClassDumpRequest {
            handle,
            message: TcMessage::default(),
        }
    }

    /// Return a mutable reference to the request message.
    pub fn message_mut(&mut self) -> &mut TcMessage {
        &mut self.message
    }

    /// Execute the request
    pub fn execute(
        self,
    ) -> impl Stream<Item = Result<TcMessage, Error>> + Send {
        let TrafficClassDumpRequest {
            mut handle,
            message,
        } = self;

        let mut req =
            NetlinkMessage::from(RouteNetlinkMessage::GetClass(message));
        req.header.flags = NLM_F_REQUEST | NLM_F_DUMP;

        match handle.request(req) {
            Ok(response) => Either::Left(response.map(move |msg| {
                Ok(try_rtnl!(msg, RouteNetlinkMessage::NewClass))
            })),
            Err(e) => {
                Either::Right(future::err::<TcMessage, Error>(e).into_stream())
            }
        }
    }

    /// Set the target of the request.
    ///
    /// `TcTarget::Block` is only valid for filter and chain requests.
    pub fn target(mut self, target: TcTarget) -> Self {
        target.apply(&mut self.message);
        self
    }

    /// Restrict the dump to the given interface index.
    pub fn dev(self, ifindex: u32) -> Self {
        self.target(TcTarget::Dev(ifindex))
    }

    /// Set parent to root.
    pub fn root(mut self) -> Self {
        set_parent(&mut self.message, TcHandle::ROOT);
        self
    }

    /// Set the parent.
    pub fn parent(mut self, parent: u32) -> Self {
        set_parent(&mut self.message, parent.into());
        self
    }
}

#[derive(Debug, Clone)]
#[must_use]
pub struct TrafficFilterDumpRequest {
    handle: Handle,
    message: TcMessage,
}

impl TrafficFilterDumpRequest {
    pub(crate) fn new(handle: Handle) -> Self {
        TrafficFilterDumpRequest {
            handle,
            message: TcMessage::default(),
        }
    }

    /// Return a mutable reference to the request message.
    pub fn message_mut(&mut self) -> &mut TcMessage {
        &mut self.message
    }

    /// Execute the request
    pub fn execute(
        self,
    ) -> impl Stream<Item = Result<TcMessage, Error>> + Send {
        let TrafficFilterDumpRequest {
            mut handle,
            message,
        } = self;

        let mut req =
            NetlinkMessage::from(RouteNetlinkMessage::GetFilter(message));
        req.header.flags = NLM_F_REQUEST | NLM_F_DUMP;

        match handle.request(req) {
            Ok(response) => Either::Left(response.map(move |msg| {
                Ok(try_rtnl!(msg, RouteNetlinkMessage::NewFilter))
            })),
            Err(e) => {
                Either::Right(future::err::<TcMessage, Error>(e).into_stream())
            }
        }
    }

    /// Set the target of the request.
    pub fn target(mut self, target: TcTarget) -> Self {
        target.apply(&mut self.message);
        self
    }

    /// Restrict the dump to the given interface index.
    pub fn dev(self, ifindex: u32) -> Self {
        self.target(TcTarget::Dev(ifindex))
    }

    /// Restrict the dump to the given shared filter block.
    pub fn block(self, block: u32) -> Self {
        self.target(TcTarget::Block(block))
    }

    /// Set the parent.
    pub fn parent(mut self, parent: u32) -> Self {
        set_parent(&mut self.message, parent.into());
        self
    }

    /// Set parent to root.
    pub fn root(mut self) -> Self {
        set_parent(&mut self.message, TcHandle::ROOT);
        self
    }

    /// Set parent to the ingress filter parent.
    pub fn parent_ingress(mut self) -> Self {
        set_parent(
            &mut self.message,
            TcHandle::new(0xffff, TcHandle::MIN_INGRESS),
        );
        self
    }

    /// Set parent to the egress filter parent.
    pub fn parent_egress(mut self) -> Self {
        set_parent(
            &mut self.message,
            TcHandle::new(0xffff, TcHandle::MIN_EGRESS),
        );
        self
    }

    /// Restrict the dump to the given chain index.
    pub fn chain(mut self, chain: u32) -> Self {
        set_chain(&mut self.message, chain);
        self
    }
}

#[derive(Debug, Clone)]
#[must_use]
pub struct TrafficChainDumpRequest {
    handle: Handle,
    message: TcMessage,
}

impl TrafficChainDumpRequest {
    pub(crate) fn new(handle: Handle) -> Self {
        TrafficChainDumpRequest {
            handle,
            message: TcMessage::default(),
        }
    }

    /// Return a mutable reference to the request message.
    pub fn message_mut(&mut self) -> &mut TcMessage {
        &mut self.message
    }

    /// Execute the request
    pub fn execute(
        self,
    ) -> impl Stream<Item = Result<TcMessage, Error>> + Send {
        let TrafficChainDumpRequest {
            mut handle,
            message,
        } = self;

        let mut req =
            NetlinkMessage::from(RouteNetlinkMessage::GetChain(message));
        req.header.flags = NLM_F_REQUEST | NLM_F_DUMP;

        match handle.request(req) {
            Ok(response) => Either::Left(response.map(move |msg| {
                Ok(try_rtnl!(msg, RouteNetlinkMessage::NewChain))
            })),
            Err(e) => {
                Either::Right(future::err::<TcMessage, Error>(e).into_stream())
            }
        }
    }

    /// Set the target of the request.
    pub fn target(mut self, target: TcTarget) -> Self {
        target.apply(&mut self.message);
        self
    }

    /// Restrict the dump to the given interface index.
    pub fn dev(self, ifindex: u32) -> Self {
        self.target(TcTarget::Dev(ifindex))
    }

    /// Restrict the dump to the given shared filter block.
    pub fn block(self, block: u32) -> Self {
        self.target(TcTarget::Block(block))
    }
}
