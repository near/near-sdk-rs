//! Checks for `__external_call`, the method an external contract call runs ([NEP-667]).
//!
//! [NEP-667]: https://github.com/near/NEPs/pull/667

use super::{AttrSigInfo, BindgenArgType, MethodKind};
use syn::Error;
use syn::spanned::Spanned;

/// The name of the one method an external contract call runs.
const EXTERNAL_CALL_METHOD: &str = "__external_call";

/// Whether `info` is the method an external contract call runs.
pub fn is_external_call_method(info: &AttrSigInfo) -> bool {
    is_external_call_ident(&info.ident)
}

/// Whether `ident` names the method an external contract call runs.
pub fn is_external_call_ident(ident: &syn::Ident) -> bool {
    ident == EXTERNAL_CALL_METHOD
}

/// Rejects a non-`pub` `__external_call`, which would not be exported.
pub fn check_external_call_visibility(ident: &syn::Ident) -> syn::Result<()> {
    if is_external_call_ident(ident) {
        return Err(Error::new(
            ident.span(),
            "`__external_call` must be `pub` to be exported: otherwise every external call fails \
             with `MethodNotFound`.",
        ));
    }
    Ok(())
}

/// Rejects a contract's `__external_call` that would fail on every call.
///
/// The run of an external call has no predecessor and no promise results, so `#[private]`,
/// which reads the predecessor, and callback parameters, which read promise results, abort it.
/// An `#[init]` method would refuse every call after the first, or with `ignore_state` reset the
/// state on every call.
pub fn check_external_call_method(info: &AttrSigInfo) -> syn::Result<()> {
    if !is_external_call_method(info) {
        return Ok(());
    }
    let mut errors = vec![];
    if matches!(info.method_kind, MethodKind::Init(_)) {
        errors.push(Error::new(
            info.ident.span(),
            "`__external_call` can't be `#[init]`: it runs on every external call, after the \
             state init.",
        ));
    }
    if info.is_private() {
        errors.push(Error::new(
            info.ident.span(),
            "`__external_call` can't be `#[private]`: an external call has no predecessor, so \
             the check would abort every call. Authenticate the input instead.",
        ));
    }
    for arg in &info.args {
        if matches!(arg.bindgen_ty, BindgenArgType::Callback { .. }) {
            errors.push(Error::new(
                arg.original.span(),
                "`__external_call` can't take callback parameters: an external call has no \
                 promise results.",
            ));
        }
    }
    match errors.into_iter().reduce(|mut acc, e| {
        acc.combine(e);
        acc
    }) {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

/// Rejects `__external_call` in a trait that describes a contract to call: the runtime fails an
/// ordinary function call to it with `ReservedMethodName`.
pub fn check_not_called(info: &AttrSigInfo) -> syn::Result<()> {
    if is_external_call_method(info) {
        return Err(Error::new(
            info.ident.span(),
            "`__external_call` can't be called from a contract: only an external call runs it, \
             and the runtime fails a function call to it with `ReservedMethodName`.",
        ));
    }
    Ok(())
}
