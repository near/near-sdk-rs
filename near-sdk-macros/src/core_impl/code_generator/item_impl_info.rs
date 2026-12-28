use crate::ItemImplInfo;
use crate::core_impl::ext::generate_ext_function_wrappers;
use crate::core_impl::info_extractor::is_external_call_method;
use proc_macro2::TokenStream as TokenStream2;
use quote::{ToTokens, quote};
use syn::{Ident, spanned::Spanned};

impl ItemImplInfo {
    /// Generate the code that wraps
    pub fn wrapper_code(&self) -> TokenStream2 {
        let mut res = TokenStream2::new();
        for method in &self.methods {
            // In a `const _`, the export adds no name that could shadow one in the module.
            let wrapper = method.method_wrapper();
            res.extend(quote! { const _: () = { #wrapper }; });
        }
        res
    }

    pub fn generate_ext_wrapper_code(&self) -> TokenStream2 {
        match syn::parse::<Ident>(self.ty.to_token_stream().into()) {
            Ok(n) => generate_ext_function_wrappers(
                &n,
                self.methods
                    .iter()
                    .map(|m| &m.attr_signature_info)
                    // A function call to `__external_call` always fails, so `ext()` offers none.
                    .filter(|info| !is_external_call_method(info)),
            ),
            Err(e) => syn::Error::new(self.ty.span(), e).to_compile_error(),
        }
    }
}
// Rustfmt removes comas.
#[rustfmt::skip]
#[cfg(test)]
mod tests {
    use syn::{parse_quote, parse_str, Attribute, ImplItemFn, ItemFn, Type};
    use crate::ItemImplInfo;
    use crate::core_impl::info_extractor::ImplItemMethodInfo;
    use crate::core_impl::utils::test_helpers::{local_insta_assert_snapshot, pretty_print_syn_str};


    #[test]
    fn exports_add_no_names_to_the_module() {
        let mut item_impl: syn::ItemImpl = parse_quote! {
            impl Hello {
                #[init]
                pub fn new() -> Self { Self {} }
                pub fn view(&self) -> u64 { 0 }
                #[private]
                pub fn call(&mut self, #[callback_unwrap] x: u64, y: u64) { }
                fn not_exported(&self) { }
            }
        };
        let code = ItemImplInfo::new(&mut item_impl).unwrap().wrapper_code();
        let items = syn::parse2::<syn::File>(code).unwrap().items;
        assert_eq!(items.len(), 3);
        for item in items {
            assert!(matches!(item, syn::Item::Const(item) if item.ident == "_"));
        }
    }

    #[test]
    fn trait_implt() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let mut method: ImplItemFn = syn::parse_str("fn method(&self) { }").unwrap();
        let method_info = ImplItemMethodInfo::new(&mut method, Some(parse_str("SomeTrait").unwrap()), impl_type).unwrap().unwrap();
        let actual = method_info.method_wrapper();
        local_insta_assert_snapshot!(pretty_print_syn_str(&actual).unwrap());
    }

    #[test]
    fn no_args_no_return_no_mut() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let mut method: ImplItemFn = syn::parse_str("pub fn method(&self) { }").unwrap();
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.method_wrapper();
        local_insta_assert_snapshot!(pretty_print_syn_str(&actual).unwrap());
    }

    /// Builds the exported wrapper for `method` and returns the original method's
    /// (post-processing) attributes alongside the parsed wrapper function.
    fn wrapper_of(mut method: ImplItemFn) -> (Vec<Attribute>, ItemFn) {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let wrapper: ItemFn = syn::parse2(method_info.method_wrapper()).unwrap();
        (method.attrs, wrapper)
    }

    fn has_inline(attrs: &[Attribute]) -> bool {
        attrs.iter().any(|attr| attr.path().is_ident("inline"))
    }

    /// `#[inline]` is meaningless on the generated `#[no_mangle] extern "C"` wrapper and
    /// triggers the `unused_attributes` lint on wasm32 builds, so it must not be forwarded
    /// — but it must stay on the original method, where it has its intended effect.
    #[test]
    fn inline_not_forwarded_to_wrapper() {
        let (original_attrs, wrapper) = wrapper_of(parse_quote! {
            #[inline]
            pub fn method(&self) { }
        });
        assert!(!has_inline(&wrapper.attrs), "`#[inline]` must not be forwarded to the wrapper");
        assert!(has_inline(&original_attrs), "`#[inline]` must be kept on the original method");
    }

    /// `#[inline(always)]` / `#[inline(never)]` must be dropped from the wrapper too.
    #[test]
    fn inline_variants_not_forwarded_to_wrapper() {
        let (original_attrs, wrapper) = wrapper_of(parse_quote! {
            #[inline(always)]
            pub fn method(&self) { }
        });
        assert!(!has_inline(&wrapper.attrs), "`#[inline(always)]` must not reach the wrapper");
        assert!(has_inline(&original_attrs), "`#[inline(always)]` must be kept on the method");
    }

    #[test]
    fn owned_no_args_no_return_no_mut() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let mut method: ImplItemFn = syn::parse_str("pub fn method(self) { }").unwrap();
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.method_wrapper();
        local_insta_assert_snapshot!(pretty_print_syn_str(&actual).unwrap());
    }


    #[test]
    fn mut_owned_no_args_no_return() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let mut method: ImplItemFn = syn::parse_str("pub fn method(mut self) { }").unwrap();
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.method_wrapper();
        local_insta_assert_snapshot!(pretty_print_syn_str(&actual).unwrap());
    }

    #[test]
    fn no_args_no_return_mut() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let mut method: ImplItemFn = syn::parse_str("pub fn method(&mut self) { }").unwrap();
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.method_wrapper();
        local_insta_assert_snapshot!(pretty_print_syn_str(&actual).unwrap());
    }

    #[test]
    fn arg_no_return_no_mut() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let mut method: ImplItemFn = syn::parse_str("pub fn method(&self, k: u64) { }").unwrap();
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.method_wrapper();
        local_insta_assert_snapshot!(pretty_print_syn_str(&actual).unwrap());
    }

    #[test]
    fn args_no_return_mut() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let mut method: ImplItemFn =
            syn::parse_str("pub fn method(&mut self, k: u64, m: Bar) { }").unwrap();
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.method_wrapper();
        local_insta_assert_snapshot!(pretty_print_syn_str(&actual).unwrap());
    }

    #[test]
    fn args_return_mut() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let mut method: ImplItemFn =
            syn::parse_str("pub fn method(&mut self, k: u64, m: Bar) -> Option<u64> { }").unwrap();
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.method_wrapper();
        local_insta_assert_snapshot!(pretty_print_syn_str(&actual).unwrap());
    }

    #[test]
    fn args_return_ref() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let mut method: ImplItemFn =
            syn::parse_str("pub fn method(&self) -> &Option<u64> { }").unwrap();
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.method_wrapper();
        local_insta_assert_snapshot!(pretty_print_syn_str(&actual).unwrap());
    }

    #[test]
    fn arg_ref() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let mut method: ImplItemFn = syn::parse_str("pub fn method(&self, k: &u64) { }").unwrap();
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.method_wrapper();
        local_insta_assert_snapshot!(pretty_print_syn_str(&actual).unwrap());
    }

    #[test]
    fn arg_mut_ref() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let mut method: ImplItemFn =
            syn::parse_str("pub fn method(&self, k: &mut u64) { }").unwrap();
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.method_wrapper();
        local_insta_assert_snapshot!(pretty_print_syn_str(&actual).unwrap());
    }

    #[test]
    fn callback_args() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let mut method: ImplItemFn = parse_quote! {
            #[private] pub fn method(&self, #[callback_unwrap] x: &mut u64, y: ::std::string::String, #[callback_unwrap] z: ::std::vec::Vec<u8>) { }
        };
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.method_wrapper();
        local_insta_assert_snapshot!(pretty_print_syn_str(&actual).unwrap());
    }

    #[test]
    fn callback_args_only() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let mut method: ImplItemFn = parse_quote! {
            #[private] pub fn method(&self, #[callback_unwrap] x: &mut u64, #[callback_unwrap] y: ::std::string::String) { }
        };
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.method_wrapper();
        local_insta_assert_snapshot!(pretty_print_syn_str(&actual).unwrap());
    }

    #[test]
    fn callback_args_results() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let mut method: ImplItemFn = parse_quote! {
            #[private] pub fn method(&self, #[callback_result] x: &mut Result<u64, PromiseError>, #[callback_result] y: Result<::std::string::String, PromiseError>) { }
        };
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.method_wrapper();
        local_insta_assert_snapshot!(pretty_print_syn_str(&actual).unwrap());
    }

    #[test]
    fn callback_args_vec() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let mut method: ImplItemFn = parse_quote! {
            #[private] pub fn method(&self, #[callback_vec] x: Vec<String>, y: String) { }
        };
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.method_wrapper();
        local_insta_assert_snapshot!(pretty_print_syn_str(&actual).unwrap());
    }

    #[test]
    fn simple_init() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let mut method: ImplItemFn = parse_quote! {
            #[init]
            pub fn method(k: &mut u64) -> Self { }
        };
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.method_wrapper();
        local_insta_assert_snapshot!(pretty_print_syn_str(&actual).unwrap());
    }

    #[test]
    fn init_no_return() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let mut method: ImplItemFn = parse_quote! {
            #[init]
            pub fn method(k: &mut u64) { }
        };
        let actual = ImplItemMethodInfo::new(&mut method, None, impl_type).map(|_| ()).unwrap_err();
        let expected = "Init function must return the contract state.";
        assert_eq!(expected, actual.to_string());
    }

    #[test]
    fn init_ignore_state() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let mut method: ImplItemFn = parse_quote! {
            #[init(ignore_state)]
            pub fn method(k: &mut u64) -> Self { }
        };
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.method_wrapper();
        local_insta_assert_snapshot!(pretty_print_syn_str(&actual).unwrap());
    }

    #[test]
    fn init_payable() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let mut method: ImplItemFn = parse_quote! {
            #[init]
            #[payable]
            pub fn method(k: &mut u64) -> Self { }
        };
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.method_wrapper();
        local_insta_assert_snapshot!(pretty_print_syn_str(&actual).unwrap());
    }

    #[test]
    fn args_return_mut_borsh() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let mut method: ImplItemFn = parse_quote! {
            #[result_serializer(borsh)]
            pub fn method(&mut self, #[serializer(borsh)] k: u64, #[serializer(borsh)]m: Bar) -> Option<u64> { }
        };
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.method_wrapper();
        local_insta_assert_snapshot!(pretty_print_syn_str(&actual).unwrap());
    }

    #[test]
    fn callback_args_mixed_serialization() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let mut method: ImplItemFn = parse_quote! {
            #[private] pub fn method(&self, #[callback_unwrap] #[serializer(borsh)] x: &mut u64, #[serializer(borsh)] y: ::std::string::String, #[callback_unwrap] #[serializer(json)] z: ::std::vec::Vec<u8>) { }
        };
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.method_wrapper();
        local_insta_assert_snapshot!(pretty_print_syn_str(&actual).unwrap());
    }

    #[test]
    fn no_args_no_return_mut_payable() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let mut method: ImplItemFn = syn::parse_str("#[payable] pub fn method(&mut self) { }").unwrap();
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.method_wrapper();
        local_insta_assert_snapshot!(pretty_print_syn_str(&actual).unwrap());
    }

    #[test]
    fn private_method() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let mut method: ImplItemFn = syn::parse_str("#[private] pub fn private_method(&mut self) { }").unwrap();
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.method_wrapper();
        local_insta_assert_snapshot!(pretty_print_syn_str(&actual).unwrap());
    }

    #[test]
    fn private_raw_identifier_method() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let mut method: ImplItemFn = syn::parse_str("#[private] pub fn r#move(&mut self) { }").unwrap();
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.method_wrapper();
        local_insta_assert_snapshot!(pretty_print_syn_str(&actual).unwrap());
    }

    #[test]
    fn deny_unknown_arguments_return_mut_method() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let mut method: ImplItemFn = parse_quote! {
            #[deny_unknown_arguments] 
            pub fn method(&mut self, k: u64, m: Bar) -> Option<u64> { }
        };
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.method_wrapper();
        local_insta_assert_snapshot!(pretty_print_syn_str(&actual).unwrap());
    }

    #[test]
    fn handle_result_json() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let mut method: ImplItemFn = parse_quote! {
            #[handle_result]
            pub fn method(&self) -> Result::<u64, &'static str> { }
        };
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.method_wrapper();
        local_insta_assert_snapshot!(pretty_print_syn_str(&actual).unwrap());
    }

    #[test]
    fn handle_result_mut() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let mut method: ImplItemFn = parse_quote! {
            #[handle_result]
            pub fn method(&mut self) -> Result<u64, &'static str> { }
        };
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.method_wrapper();
        local_insta_assert_snapshot!(pretty_print_syn_str(&actual).unwrap());
    }

    #[test]
    fn handle_result_borsh() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let mut method: ImplItemFn = parse_quote! {
            #[handle_result]
            #[result_serializer(borsh)]
            pub fn method(&self) -> Result<u64, &'static str> { }
        };
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.method_wrapper();
        local_insta_assert_snapshot!(pretty_print_syn_str(&actual).unwrap());
    }

    #[test]
    fn handle_result_init() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let mut method: ImplItemFn = parse_quote! {
            #[init]
            #[handle_result]
            pub fn new() -> Result<Self, &'static str> { }
        };
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.method_wrapper();
        local_insta_assert_snapshot!(pretty_print_syn_str(&actual).unwrap());
    }

    #[test]
    fn handle_result_init_ignore_state() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let mut method: ImplItemFn = parse_quote! {
            #[init(ignore_state)]
            #[handle_result]
            pub fn new() -> Result<Self, &'static str> { }
        };
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.method_wrapper();
        local_insta_assert_snapshot!(pretty_print_syn_str(&actual).unwrap());
    }

    #[test]
    fn handle_no_self() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let mut method: ImplItemFn = syn::parse_str("pub fn method() { }").unwrap();
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.method_wrapper();
        local_insta_assert_snapshot!(pretty_print_syn_str(&actual).unwrap());
    }

    #[test]
    fn init_private() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();
        let mut method: ImplItemFn = parse_quote! {
            #[init]
            #[private]
            pub fn new() -> Self { }
        };
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.method_wrapper();
        local_insta_assert_snapshot!(pretty_print_syn_str(&actual).unwrap());
    }

    #[test]
    fn private_init_generates_same_code_as_init_private() {
        let impl_type: Type = syn::parse_str("Hello").unwrap();

        // #[init] #[private] order
        let mut method1: ImplItemFn = parse_quote! {
            #[init]
            #[private]
            pub fn new() -> Self { }
        };
        let method_info1 =
            ImplItemMethodInfo::new(&mut method1, None, impl_type.clone()).unwrap().unwrap();
        let code1 = pretty_print_syn_str(&method_info1.method_wrapper()).unwrap();

        // #[private] #[init] order (reversed)
        let mut method2: ImplItemFn = parse_quote! {
            #[private]
            #[init]
            pub fn new() -> Self { }
        };
        let method_info2 =
            ImplItemMethodInfo::new(&mut method2, None, impl_type).unwrap().unwrap();
        let code2 = pretty_print_syn_str(&method_info2.method_wrapper()).unwrap();

        assert_eq!(code1, code2, "Attribute order should not affect generated code");
    }
}
