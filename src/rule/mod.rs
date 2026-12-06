// SPDX-License-Identifier: MIT

mod add;
mod builder;
mod del;
mod dump;
mod handle;

pub use self::{
    add::RuleNewRequest, builder::RuleMessageBuilder, del::RuleDelRequest,
    dump::RuleDumpRequest, handle::RuleHandle,
};

/// Historical name for the route rule dump request.
pub type RuleGetRequest = RuleDumpRequest;
