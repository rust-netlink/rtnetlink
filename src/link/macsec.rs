// SPDX-License-Identifier: MIT

use netlink_packet_core::DefaultNla;
use netlink_packet_route::link::{
    InfoMacsec, MacsecCipherId, MacsecOffload, MacsecSci, MacsecValidate,
};

use crate::{
    link::LinkMessageBuilder,
    packet_route::link::{InfoData, InfoKind},
};

/// Represent MACsec interface.
/// Example code on creating a MACsec interface
/// ```no_run
/// use rtnetlink::{new_connection, LinkMacSec};
///
/// #[tokio::main]
/// async fn main() -> Result<(), String> {
///     let (connection, handle, _) = new_connection().unwrap();
///     tokio::spawn(connection);
///
///     handle
///         .link()
///         .add(
///             LinkMacSec::new("macsec0", 10)
///                 .up()
///                 .build(),
///         )
///         .execute()
///         .await
///         .map_err(|e| format!("{e}"))
/// }
/// ```
///
/// Please check `LinkMessageBuilder::<LinkMacSec>` for more detail.
#[derive(Clone, Default, Debug)]
#[non_exhaustive]
pub struct LinkMacSec;

impl LinkMacSec {
    /// Wrapper of `LinkMessageBuilder::<LinkMacSec>::new().link().mode()`
    pub fn new(
        name: impl Into<String>,
        base_iface_index: u32,
    ) -> LinkMessageBuilder<Self> {
        LinkMessageBuilder::<LinkMacSec>::new(name).link(base_iface_index)
    }
}

impl LinkMessageBuilder<LinkMacSec> {
    /// Create [LinkMessageBuilder] for MACSEC
    pub fn new(name: impl Into<String>) -> Self {
        LinkMessageBuilder::<LinkMacSec>::new_with_info_kind(InfoKind::Macsec)
            .name(name)
    }

    pub fn append_info_data(mut self, info: InfoMacsec) -> Self {
        if let InfoData::Macsec(infos) = self
            .info_data
            .get_or_insert_with(|| InfoData::Macsec(Vec::new()))
        {
            infos.push(info);
        }
        self
    }

    pub fn sci(self, sci: MacsecSci) -> Self {
        self.append_info_data(InfoMacsec::Sci(sci))
    }

    pub fn port(self, port: u16) -> Self {
        self.append_info_data(InfoMacsec::Port(port))
    }

    pub fn icv_len(self, icv_len: u8) -> Self {
        self.append_info_data(InfoMacsec::IcvLen(icv_len))
    }

    pub fn cipher_suite(self, cipher_suite: MacsecCipherId) -> Self {
        self.append_info_data(InfoMacsec::CipherSuite(cipher_suite))
    }

    pub fn window(self, window: u32) -> Self {
        self.append_info_data(InfoMacsec::Window(window))
    }

    pub fn encoding_sa(self, encoding_sa: u8) -> Self {
        self.append_info_data(InfoMacsec::EncodingSa(encoding_sa))
    }

    pub fn encrypt(self, encrypt: bool) -> Self {
        self.append_info_data(InfoMacsec::Encrypt(encrypt))
    }

    pub fn protect(self, protect: bool) -> Self {
        self.append_info_data(InfoMacsec::Protect(protect))
    }

    pub fn inc_sci(self, inc_sci: bool) -> Self {
        self.append_info_data(InfoMacsec::IncSci(inc_sci))
    }

    pub fn es(self, es: bool) -> Self {
        self.append_info_data(InfoMacsec::Es(es))
    }

    pub fn scb(self, scb: bool) -> Self {
        self.append_info_data(InfoMacsec::Scb(scb))
    }

    pub fn replay_protect(self, replay_protect: bool) -> Self {
        self.append_info_data(InfoMacsec::ReplayProtect(replay_protect))
    }

    pub fn validation(self, validation: MacsecValidate) -> Self {
        self.append_info_data(InfoMacsec::Validation(validation))
    }

    pub fn offload(self, offload: MacsecOffload) -> Self {
        self.append_info_data(InfoMacsec::Offload(offload))
    }

    pub fn other(self, other: DefaultNla) -> Self {
        self.append_info_data(InfoMacsec::Other(other))
    }
}
