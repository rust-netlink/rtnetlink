// SPDX-License-Identifier: MIT

mod add;
mod builder;
mod del;
mod dump;
mod handle;
mod lookup;

pub use self::{
    add::NeighbourNewRequest, builder::NeighbourMessageBuilder,
    del::NeighbourDelRequest, dump::NeighbourDumpRequest,
    handle::NeighbourHandle, lookup::NeighbourLookupRequest,
};

/// Historical name for the neighbour dump request.
pub type NeighbourGetRequest = NeighbourDumpRequest;
