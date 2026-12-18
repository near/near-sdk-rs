use syn::ext::IdentExt;

/// The unmangled symbols without a `__` prefix that the wasm32-unknown-unknown sysroot defines,
/// from Rust 1.95.0 to the nightly of December 15, 2026.
const TOOLCHAIN_SYMBOLS: &str = include_str!("toolchain_symbols.txt");

/// Makes an exported method that would replace a toolchain symbol or the Wasm's `memory` export
/// a compile error. `#[allow_toolchain_symbol]`, which this removes, keeps a toolchain name.
///
/// The error goes into the method's body, so a `#[cfg]` on the method applies to it too.
pub fn check_export_name(
    attrs: &mut Vec<syn::Attribute>,
    ident: &syn::Ident,
    block: &mut syn::Block,
) {
    let attr_count = attrs.len();
    attrs.retain(|attr| {
        let allow = attr.path().is_ident("allow_toolchain_symbol");
        if allow && !matches!(attr.meta, syn::Meta::Path(_)) {
            let error =
                syn::Error::new_spanned(attr, "`#[allow_toolchain_symbol]` takes no arguments.")
                    .to_compile_error();
            block.stmts.insert(0, syn::parse_quote! { #error; });
        }
        !allow
    });
    let name = ident.unraw().to_string();
    let message = if name == "memory" {
        "a contract method can't be named `memory`: the contract's Wasm exports its memory under \
         that name, and with a second export of the same name every call to the contract fails. \
         Rename the method."
            .to_string()
    } else if attrs.len() == attr_count
        && ((name.starts_with("__") && name != "__external_call")
            || TOOLCHAIN_SYMBOLS.lines().any(|symbol| symbol == name))
    {
        format!(
            "a contract method can't be named `{name}`: it is exported as the symbol `{name}`, \
             which is reserved for the Rust toolchain. In the contract's Wasm the method would \
             replace the toolchain's function of that name, such as the one behind `f64::round` \
             for a method named `round`. Rename the method, or keep the name with \
             `#[allow_toolchain_symbol]` if the contract and its dependencies never use that \
             function.",
        )
    } else {
        return;
    };
    let error = syn::Error::new(ident.span(), message).to_compile_error();
    block.stmts.insert(0, syn::parse_quote! { #error; });
}

#[cfg(test)]
mod tests {
    use crate::core_impl::info_extractor::ImplItemMethodInfo;

    #[test]
    fn reserved_method_names() {
        let rejected = |method: &str| {
            let mut method: syn::ImplItemFn = syn::parse_str(method).unwrap();
            ImplItemMethodInfo::new(&mut method, None, syn::parse_quote!(Hello)).unwrap();
            assert!(method.attrs.is_empty());
            !method.block.stmts.is_empty()
        };
        assert!(rejected("pub fn round(&self) {}"));
        assert!(rejected("pub fn r#__anything(&self) {}"));
        assert!(rejected("#[allow_toolchain_symbol] pub fn memory(&self) {}"));
        assert!(!rejected("#[allow_toolchain_symbol] pub fn round(&self) {}"));
        assert!(rejected("#[allow_toolchain_symbol(false)] pub fn round(&self) {}"));
        assert!(!rejected("pub fn __external_call(&mut self) {}"));
        assert!(!rejected("pub fn rounded(&self) {}"));
        assert!(!rejected("fn round(&self) {}"));
    }
}
