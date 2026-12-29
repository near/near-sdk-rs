use proc_macro2::{Group, Ident, TokenStream as TokenStream2, TokenTree};
use quote::{ToTokens, format_ident, quote};
use syn::ext::IdentExt;
use syn::punctuated::Punctuated;
use syn::{
    Attribute, Expr, Generics, Lit::Str, Meta, Meta::NameValue, MetaNameValue, Token, Type,
    parse_quote,
};

use crate::core_impl::{
    BindgenArgType, CallbackBindgenArgType, ImplItemMethodInfo, ItemImplInfo, MethodKind,
    ReturnKind, SerializerType, utils,
};

pub fn generate(i: &ItemImplInfo) -> TokenStream2 {
    if i.methods.is_empty() {
        // Short-circuit if there are no public functions to export to ABI
        return TokenStream2::new();
    }

    let functions = i.methods.iter().map(|m| {
        let cfgs = m
            .attr_signature_info
            .non_bindgen_attrs
            .iter()
            .filter(|a| a.path().is_ident("cfg") && applies_to_abi(&a.meta));
        let function = m.abi_struct();
        quote! { #(#cfgs)* #function }
    });
    let near_abi_symbol = abi_symbol(&i.methods[0]);
    quote! {
        #[cfg(not(target_arch = "wasm32"))]
        const _: () = {
            #[unsafe(no_mangle)]
            pub extern "C" fn #near_abi_symbol() -> (*const u8, usize) {
                use ::std::string::String;

                let mut schema_generator = ::near_sdk::schemars::r#gen::SchemaGenerator::default();
                let functions = vec![#(#functions),*];
                let mut data = ::std::mem::ManuallyDrop::new(
                    ::near_sdk::serde_json::to_vec(&::near_sdk::__private::ChunkedAbiEntry::new(
                        functions,
                        schema_generator.into_root_schema_for::<String>(),
                    ))
                    .unwrap(),
                );
                data.shrink_to_fit();
                assert!(data.len() == data.capacity());
                (data.as_ptr(), data.len())
            }
        };
    }
}

/// Names the ABI symbol of an impl block after its first method and the conditions of that method.
/// Two blocks can start with two `#[cfg]` versions of one method, and need different symbols.
fn abi_symbol(first_method: &ImplItemMethodInfo) -> Ident {
    let mut symbol = format_ident!("__near_abi_{}", first_method.attr_signature_info.ident);
    for attr in &first_method.attr_signature_info.non_bindgen_attrs {
        if !attr.path().is_ident("cfg") {
            continue;
        }
        let mut condition = String::new();
        for byte in attr.meta.to_token_stream().to_string().bytes() {
            if byte.is_ascii_alphanumeric() {
                condition.push(byte.into());
            } else {
                condition.push_str(&format!("_{byte:02x}"));
            }
        }
        symbol = format_ident!("{symbol}_{condition}");
    }
    symbol
}

/// The ABI comes from a separate native dev build. Features apply to it too, and `--abi-features`
/// of `cargo near` changes them on purpose. `near`, `target_arch` or `debug_assertions` differ from
/// the Wasm build, so they must not remove an ABI entry.
fn applies_to_abi(cfg: &Meta) -> bool {
    match cfg {
        Meta::Path(name) => name.is_ident("test"),
        Meta::NameValue(pair) => pair.path.is_ident("feature"),
        Meta::List(list) => list
            .parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)
            .is_ok_and(|inner| inner.iter().all(applies_to_abi)),
    }
}

impl ImplItemMethodInfo {
    /// Generates ABI struct for this function.
    ///
    /// # Example:
    /// The following function:
    /// ```ignore
    /// /// I am a function.
    /// #[handle_result]
    /// pub fn f3(&mut self, arg0: FancyStruct, arg1: u64) -> Result<IsOk, Error> { }
    /// ```
    /// will produce this struct:
    /// ```ignore
    /// near_sdk::__private::AbiFunction {
    ///     name: "f3".to_string(),
    ///     doc: Some(" I am a function.".to_string()),
    ///     kind: near_sdk::__private::AbiFunctionKind::Call,
    ///     modifiers: vec![],
    ///     params: near_sdk::__private::AbiParameters::Json {
    ///         args: vec![
    ///             near_sdk::__private::AbiJsonParameter {
    ///                 name: "arg0".to_string(),
    ///                 type_schema: schema_generator.subschema_for::<FancyStruct>(),
    ///             },
    ///             near_sdk::__private::AbiJsonParameter {
    ///                 name: "arg1".to_string(),
    ///                 type_schema: schema_generator.subschema_for::<u64>(),
    ///             }
    ///         ]
    ///     },
    ///     callbacks: vec![],
    ///     callbacks_vec: None,
    ///     result: Some(near_sdk::__private::AbiType::Json {
    ///         type_schema: schema_generator.subschema_for::<IsOk>(),
    ///     })
    /// }
    /// ```
    /// If args are serialized with Borsh it will not include `#[derive(::near_sdk::borsh::BorshSchema)]`.
    pub fn abi_struct(&self) -> TokenStream2 {
        let attr_signature_info = &self.attr_signature_info;

        let function_name_str = attr_signature_info.ident.unraw().to_string();
        let function_doc = match parse_rustdoc(&attr_signature_info.non_bindgen_attrs) {
            Some(doc) => quote! { ::std::option::Option::Some(::std::string::String::from(#doc)) },
            None => quote! { ::std::option::Option::None },
        };
        let mut modifiers = vec![];
        let kind = match &attr_signature_info.method_kind {
            // The private check reads the predecessor account, which view calls can't access.
            MethodKind::View(view_method) if view_method.is_private => {
                quote! { ::near_sdk::__private::AbiFunctionKind::Call }
            }
            // Callback arguments read promise results, which view calls can't access either.
            MethodKind::View(_)
                if attr_signature_info
                    .args
                    .iter()
                    .any(|arg| matches!(arg.bindgen_ty, BindgenArgType::Callback { .. })) =>
            {
                quote! { ::near_sdk::__private::AbiFunctionKind::Call }
            }
            MethodKind::View(_) => quote! { ::near_sdk::__private::AbiFunctionKind::View },
            MethodKind::Call(_) => {
                quote! { ::near_sdk::__private::AbiFunctionKind::Call }
            }
            MethodKind::Init(_) => {
                modifiers.push(quote! { ::near_sdk::__private::AbiFunctionModifier::Init });
                quote! { ::near_sdk::__private::AbiFunctionKind::Call }
            }
        };
        if attr_signature_info.is_payable() {
            modifiers.push(quote! { ::near_sdk::__private::AbiFunctionModifier::Payable });
        }
        if attr_signature_info.is_private() {
            modifiers.push(quote! { ::near_sdk::__private::AbiFunctionModifier::Private });
        }
        let modifiers = quote! {
            ::std::vec![#(#modifiers),*]
        };

        let mut params = Vec::<TokenStream2>::new();
        let mut callbacks = Vec::<TokenStream2>::new();
        let mut callback_vec: Option<TokenStream2> = None;
        for arg in &attr_signature_info.args {
            let typ = &arg.ty;
            let arg_name = arg.ident.unraw().to_string();
            match arg.bindgen_ty {
                BindgenArgType::Regular => {
                    let schema = generate_schema(typ, &arg.serializer_ty);
                    match arg.serializer_ty {
                        SerializerType::JSON => params.push(quote! {
                            ::near_sdk::__private::AbiJsonParameter {
                                name: ::std::string::String::from(#arg_name),
                                type_schema: #schema,
                            }
                        }),
                        SerializerType::Borsh => params.push(quote! {
                            ::near_sdk::__private::AbiBorshParameter {
                                name: ::std::string::String::from(#arg_name),
                                type_schema: #schema,
                            }
                        }),
                    };
                }
                BindgenArgType::Callback { ty: CallbackBindgenArgType::Arg, .. } => {
                    callbacks.push(generate_abi_type(typ, &arg.serializer_ty));
                }
                BindgenArgType::Callback { ty: CallbackBindgenArgType::ResultArg, .. } => {
                    let typ = if let Some(ok_type) = utils::extract_ok_type(typ) {
                        ok_type
                    } else {
                        return syn::Error::new_spanned(
                            &arg.ty,
                            "Function parameters marked with \
                                #[callback_result] should have type Result<T, PromiseError>",
                        )
                        .into_compile_error();
                    };
                    callbacks.push(generate_abi_type(typ, &arg.serializer_ty));
                }
                BindgenArgType::Callback { ty: CallbackBindgenArgType::ArgVec, .. } => {
                    // `AttrSigInfo::new` already rejects more than one `#[callback_vec]` parameter.
                    let Some(typ) = utils::extract_vec_type(typ) else {
                        return syn::Error::new_spanned(
                            &arg.ty,
                            "Function parameters marked with #[callback_vec] should have type Vec<T>",
                        )
                        .into_compile_error();
                    };
                    let abi_type = generate_abi_type(typ, &arg.serializer_ty);
                    callback_vec = Some(quote! { ::std::option::Option::Some(#abi_type) });
                }
            };
        }
        let params = match attr_signature_info.input_serializer {
            SerializerType::JSON => quote! {
                ::near_sdk::__private::AbiParameters::Json {
                    args: ::std::vec![#(#params),*]
                }
            },
            SerializerType::Borsh => quote! {
                ::near_sdk::__private::AbiParameters::Borsh {
                    args: ::std::vec![#(#params),*]
                }
            },
        };
        let callback_vec = callback_vec.unwrap_or(quote! { ::std::option::Option::None });

        let result = self.abi_result_tokens();

        let abi_function = quote! {
             ::near_sdk::__private::AbiFunction {
                 name: ::std::string::String::from(#function_name_str),
                 doc: #function_doc,
                 kind: #kind,
                 modifiers: #modifiers,
                 params: #params,
                 callbacks: ::std::vec![#(#callbacks),*],
                 callbacks_vec: #callback_vec,
                 result: #result
             }
        };
        // The struct is built outside of the method, where the method's lifetimes aren't declared.
        make_lifetimes_static(abi_function, &attr_signature_info.original_sig.generics)
    }

    fn abi_result_tokens(&self) -> TokenStream2 {
        use ReturnKind::*;

        match &self.attr_signature_info.returns.kind {
            Default => quote! { ::std::option::Option::None },
            General(ty) => self.abi_result_tokens_with_return_value(ty),
            HandlesResult(ty) => {
                // extract the `Ok` type from the result
                let ty = parse_quote! { <#ty as near_sdk::__private::ResultTypeExt>::Okay };
                self.abi_result_tokens_with_return_value(&ty)
            }
        }
    }

    fn abi_result_tokens_with_return_value(&self, return_value_type: &Type) -> TokenStream2 {
        use MethodKind::*;

        let some_abi_type = |result_serializer: &SerializerType| {
            let abi_type = generate_abi_type(return_value_type, result_serializer);
            quote! { ::std::option::Option::Some(#abi_type) }
        };

        match &self.attr_signature_info.method_kind {
            Call(call_method) => some_abi_type(&call_method.result_serializer),
            // Init methods don't return a value, they just save the newly created contract state.
            Init(_) => quote! { ::std::option::Option::None },
            View(view_method) => some_abi_type(&view_method.result_serializer),
        }
    }
}

/// Replaces the lifetimes declared in `generics` with `'static`.
fn make_lifetimes_static(tokens: TokenStream2, generics: &Generics) -> TokenStream2 {
    let mut after_apostrophe = false;
    tokens
        .into_iter()
        .map(|token| {
            // A lifetime is an apostrophe followed by an identifier.
            let is_lifetime = after_apostrophe;
            after_apostrophe = matches!(&token, TokenTree::Punct(punct) if punct.as_char() == '\'');
            match token {
                TokenTree::Ident(ident)
                    if is_lifetime && generics.lifetimes().any(|l| l.lifetime.ident == ident) =>
                {
                    Ident::new("static", ident.span()).into()
                }
                TokenTree::Group(group) => {
                    let stream = make_lifetimes_static(group.stream(), generics);
                    let mut new_group = Group::new(group.delimiter(), stream);
                    new_group.set_span(group.span());
                    new_group.into()
                }
                token => token,
            }
        })
        .collect()
}

fn generate_schema(ty: &Type, serializer_type: &SerializerType) -> TokenStream2 {
    match serializer_type {
        SerializerType::JSON => quote! {
            schema_generator.subschema_for::<#ty>()
        },
        SerializerType::Borsh => quote! {
            ::near_sdk::borsh::schema_container_of::<#ty>()
        },
    }
}

fn generate_abi_type(ty: &Type, serializer_type: &SerializerType) -> TokenStream2 {
    let schema = generate_schema(ty, serializer_type);
    match serializer_type {
        SerializerType::JSON => quote! {
            ::near_sdk::__private::AbiType::Json {
                type_schema: #schema,
            }
        },
        SerializerType::Borsh => quote! {
            ::near_sdk::__private::AbiType::Borsh {
                type_schema: #schema,
            }
        },
    }
}

pub fn parse_rustdoc(attrs: &[Attribute]) -> Option<String> {
    let doc = attrs
        .iter()
        .filter_map(|attr| {
            if attr.path().is_ident("doc")
                && let NameValue(MetaNameValue { value: Expr::Lit(value), .. }) = attr.meta.clone()
                && let Str(doc) = value.lit
            {
                return Some(doc.value());
            }
            None
        })
        .collect::<Vec<_>>()
        .join("\n");

    if doc.is_empty() { None } else { Some(doc) }
}

// Rustfmt removes comas.
#[rustfmt::skip]
#[cfg(test)]
mod tests {
    use proc_macro2::TokenStream;
    use syn::{parse_quote, Type};
    use crate::core_impl::ImplItemMethodInfo;
    use crate::core_impl::utils::test_helpers::{local_insta_assert_snapshot, pretty_print_syn_str};
    use quote::quote;


    fn pretty_print_fn_body_syn_str(input: TokenStream) -> String {
        let input =  quote!(
            fn main() {
            #input
            }
        );
        let res = pretty_print_syn_str(&input).unwrap();
       res.strip_prefix("fn main() {\n").unwrap().strip_suffix("}\n").unwrap().to_string()
    }
    
    #[test]
    fn test_generate_abi_fallible_json() {
        let impl_type: Type = syn::parse_str("Test").unwrap();
        let mut method = parse_quote! {
            /// I am a function.
            #[handle_result]
            pub fn f3(&mut self, arg0: FancyStruct, arg1: u64) -> Result<IsOk, Error> { }
        };
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.abi_struct();

        local_insta_assert_snapshot!(pretty_print_fn_body_syn_str(actual));
    }

    #[test]
    fn test_generate_abi_fallible_borsh() {
        let impl_type: Type = syn::parse_str("Test").unwrap();
        let mut method = parse_quote! {
            #[result_serializer(borsh)]
            #[payable]
            #[handle_result]
            pub fn f3(&mut self, #[serializer(borsh)] arg0: FancyStruct) -> Result<IsOk, Error> { }
        };
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.abi_struct();

        local_insta_assert_snapshot!(pretty_print_fn_body_syn_str(actual));
    }
    
    #[test]
    fn test_generate_abi_private_callback_vec() {
        let impl_type: Type = syn::parse_str("Test").unwrap();
        let mut method = parse_quote! {
            #[private] 
            pub fn method(
                &self, 
                #[callback_vec] #[serializer(borsh)] x: Vec<String>,
            ) -> bool { }
        };
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.abi_struct();
       
        local_insta_assert_snapshot!(pretty_print_fn_body_syn_str(actual));
    }
    
    #[test]
    fn test_generate_abi_private_no_self() {
        let impl_type: Type = syn::parse_str("Test").unwrap();
        let mut method = parse_quote! {
            #[private]
            pub fn on_done(#[callback_unwrap] value: u64) -> u64 { }
        };
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.abi_struct();

        local_insta_assert_snapshot!(pretty_print_fn_body_syn_str(actual));
    }

    #[test]
    fn test_generate_abi_callback_args() {
        let impl_type: Type = syn::parse_str("Test").unwrap();
        let mut method = parse_quote! {
            pub fn method(&self, #[callback_unwrap] #[serializer(borsh)] x: &mut u64, #[serializer(borsh)] y: String, #[callback_unwrap] #[serializer(json)] z: Vec<u8>) { }
        };
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.abi_struct();

        local_insta_assert_snapshot!(pretty_print_fn_body_syn_str(actual));
    }
    
    #[test]
    fn test_generate_abi_callback_vec() {
        let impl_type: Type = syn::parse_str("Test").unwrap();
        let mut method = parse_quote! {
            pub fn method(&self, #[callback_vec] x: Vec<String>) -> bool { }
        };
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.abi_struct();

        local_insta_assert_snapshot!(pretty_print_fn_body_syn_str(actual));
    }
    
    #[test]
    fn test_generate_abi_callback_no_self() {
        let impl_type: Type = syn::parse_str("Test").unwrap();
        let mut method = parse_quote! {
            pub fn on_done(#[callback_result] value: Result<u64, PromiseError>) -> bool { }
        };
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.abi_struct();

        local_insta_assert_snapshot!(pretty_print_fn_body_syn_str(actual));
    }
    
    #[test]
    fn test_generate_abi_init_ignore_state() {
        let impl_type: Type = syn::parse_str("Test").unwrap();
        let mut method = parse_quote! {
            #[init(ignore_state)]
            pub fn new() -> u64 { }
        };
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.abi_struct();

        local_insta_assert_snapshot!(pretty_print_fn_body_syn_str(actual));
    }
    
    #[test]
    fn test_generate_abi_no_return() {
        let impl_type: Type = syn::parse_str("Test").unwrap();
        let mut method = parse_quote! {
            pub fn method() { }
        };
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.abi_struct();

        local_insta_assert_snapshot!(pretty_print_fn_body_syn_str(actual));
    }

    #[test]
    fn test_generate_abi_method_lifetimes() {
        let impl_type: Type = syn::parse_str("Test").unwrap();
        let mut method = parse_quote! {
            pub fn method<'a, 'b>(&self, x: &'a [Cow<'b, str>; 2]) -> Option<(&'a u32, Cow<'b, str>)> { }
        };
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.abi_struct();

        local_insta_assert_snapshot!(pretty_print_fn_body_syn_str(actual));
    }

    #[test]
    fn test_generate_abi_method_lifetimes_fallible_borsh() {
        let impl_type: Type = syn::parse_str("Test").unwrap();
        let mut method = parse_quote! {
            #[handle_result]
            #[result_serializer(borsh)]
            pub fn method<'a>(&'a self) -> Result<Cow<'a, str>, Error> { }
        };
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.abi_struct();

        local_insta_assert_snapshot!(pretty_print_fn_body_syn_str(actual));
    }

    fn abi_symbol(mut item_impl: syn::ItemImpl) -> String {
        let item_impl_info = crate::core_impl::ItemImplInfo::new(&mut item_impl).unwrap();
        super::abi_symbol(&item_impl_info.methods[0]).to_string()
    }

    #[test]
    fn test_abi_symbol_without_cfg() {
        let actual = abi_symbol(parse_quote! {
            impl Test {
                /// Docs
                #[handle_result]
                pub fn now(&self) -> Result<u64, String> { Ok(0) }
            }
        });

        assert_eq!(actual, "__near_abi_now");
    }

    #[test]
    fn test_abi_symbol_differs_by_cfg() {
        let symbols = [
            abi_symbol(parse_quote! { impl Test { pub fn now(&self) { } } }),
            abi_symbol(parse_quote! { impl Test { #[cfg(test)] pub fn now(&self) { } } }),
            abi_symbol(parse_quote! { impl Test { #[cfg(not(test))] pub fn now(&self) { } } }),
            abi_symbol(parse_quote! { impl Test { #[cfg(feature = "a-b")] pub fn now(&self) { } } }),
            abi_symbol(parse_quote! { impl Test { #[cfg(feature = "a_b")] pub fn now(&self) { } } }),
            abi_symbol(parse_quote! { impl Test { #[cfg(test)] #[cfg(near)] pub fn now(&self) { } } }),
        ];

        for (i, symbol) in symbols.iter().enumerate() {
            assert!(symbol.starts_with("__near_abi_now"), "{symbol}");
            assert!(!symbols[..i].contains(symbol), "{symbol}");
        }
    }

    #[test]
    fn test_generate_abi_init_private() {
        let impl_type: Type = syn::parse_str("Test").unwrap();
        let mut method = parse_quote! {
            #[init]
            #[private]
            pub fn new(#[callback_vec] x: Vec<String>) -> Self { }
        };
        let method_info = ImplItemMethodInfo::new(&mut method, None, impl_type).unwrap().unwrap();
        let actual = method_info.abi_struct();

        local_insta_assert_snapshot!(pretty_print_fn_body_syn_str(actual));
    }
}
