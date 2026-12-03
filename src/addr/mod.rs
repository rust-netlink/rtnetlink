// SPDX-License-Identifier: MIT

mod add;
mod builder;
mod del;
mod dump;
mod handle;
mod lookup;

pub use self::{
    add::AddressNewRequest, builder::AddressMessageBuilder,
    del::AddressDelRequest, dump::AddressDumpRequest, handle::AddressHandle,
    lookup::AddressLookupRequest,
};

/// Historical name for the address dump request.
pub type AddressGetRequest = AddressDumpRequest;
