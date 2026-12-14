//! Embed a protocol descriptor built at expansion time as static JSON so the
//! generated `descriptor()` function stays tiny instead of emitting thousands
//! of inline `String::from` / `vec!` allocations and unwind cleanup pads.

use bern_protocol::ProtocolDescriptor;
use proc_macro2::TokenStream;
use quote::quote;

/// Emit an expression reconstructing `descriptor` from embedded static JSON.
pub fn tokens(descriptor: &ProtocolDescriptor) -> TokenStream {
    let json = descriptor.to_json();
    quote!(::bern::__private::protocol::ProtocolDescriptor::from_json(#json))
}
