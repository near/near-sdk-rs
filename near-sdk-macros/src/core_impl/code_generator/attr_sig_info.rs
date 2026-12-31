use proc_macro2::TokenStream as TokenStream2;

use crate::CallbackBindgenArgType;
use crate::core_impl::info_extractor::{ArgInfo, AttrSigInfo, BindgenArgType, SerializerType};
use crate::core_impl::{MethodKind, utils};
use quote::quote;

impl AttrSigInfo {
    /// Whether the signature has function arguments.
    pub fn has_input_args(&self) -> bool {
        self.input_args().next().is_some()
    }

    /// Whether the method has `payable` attribute.
    /// Only available when `__abi-generate` feature is enabled as it's only in the abi generator
    /// currently.
    #[cfg(feature = "__abi-generate")]
    pub fn is_payable(&self) -> bool {
        use MethodKind::*;

        match &self.method_kind {
            Call(call_method) => call_method.is_payable,
            Init(init_method) => init_method.is_payable,
            View(_) => false,
        }
    }

    /// Whether the method has `private` attribute.
    pub fn is_private(&self) -> bool {
        use MethodKind::*;

        match &self.method_kind {
            Call(call_method) => call_method.is_private,
            Init(init_method) => init_method.is_private,
            View(view_method) => view_method.is_private,
        }
    }

    /// Whether the method has `deny_unknown_arguments` attribute.
    pub fn deny_unknown_arguments(&self) -> bool {
        use MethodKind::*;

        match &self.method_kind {
            Call(call_method) => call_method.deny_unknown_arguments,
            Init(init_method) => init_method.deny_unknown_arguments,
            View(view_method) => view_method.deny_unknown_arguments,
        }
    }

    pub fn input_struct_ser(&self) -> TokenStream2 {
        let args: Vec<_> = self.input_args().collect();
        assert!(
            !args.is_empty(),
            "Can only generate input struct for when input args are specified"
        );
        let attribute = match &self.input_serializer {
            SerializerType::JSON => quote! {
                #[derive(::near_sdk::serde::Serialize)]
                #[serde(crate = "::near_sdk::serde")]
            },
            SerializerType::Borsh => quote! {
                #[derive(::near_sdk::borsh::BorshSerialize)]
                #[borsh(crate = "::near_sdk::borsh")]
            },
        };
        let mut fields = TokenStream2::new();
        for arg in args {
            let ArgInfo { ty, ident, .. } = &arg;
            fields.extend(quote! {
                #ident: &'nearinput #ty,
            });
        }
        quote! {
            #attribute
            struct Input<'nearinput> {
                #fields
            }
        }
    }
    /// Create struct representing input arguments to deserialize.
    ///
    /// Code generated is based on the serialization type of `Self::input_serializer`.
    ///
    /// Each argument is getting converted to a field in a struct. Specifically argument:
    /// `ATTRIBUTES ref mut binding @ SUBPATTERN : TYPE` is getting converted to:
    /// `binding: SUBTYPE,` where `TYPE` is one of the following: `& SUBTYPE`, `&mut SUBTYPE`,
    /// and `SUBTYPE` is one of the following: `[T; n]`, path like
    /// `std::collections::HashMap<SUBTYPE, SUBTYPE>`, or tuple `(SUBTYPE0, SUBTYPE1, ...)`.
    /// # Example
    /// ```rust
    /// struct Input {
    ///   arg0: Vec<String>,
    ///   arg1: [u64; 10],
    ///   arg2: (u64, Vec<String>),
    /// }
    /// ```
    pub fn input_struct_deser(&self) -> TokenStream2 {
        let args: Vec<_> = self.input_args().collect();
        assert!(
            !args.is_empty(),
            "Can only generate input struct for when input args are specified"
        );
        let attribute = match &self.input_serializer {
            SerializerType::JSON => {
                let deny_fields_attr = if self.deny_unknown_arguments() {
                    quote! { deny_unknown_fields }
                } else {
                    quote! {}
                };
                quote! {
                    #[derive(::near_sdk::serde::Deserialize)]
                    #[serde(crate = "::near_sdk::serde", #deny_fields_attr)]
                }
            }
            SerializerType::Borsh => quote! {
                #[derive(::near_sdk::borsh::BorshDeserialize)]
                #[borsh(crate = "::near_sdk::borsh")]
            },
        };
        let mut fields = TokenStream2::new();
        for arg in args {
            let ArgInfo { ty, ident, .. } = &arg;
            fields.extend(quote! {
                #ident: #ty,
            });
        }
        quote! {
            #attribute
            struct Input {
                #fields
            }
        }
    }

    /// Create pattern that decomposes input struct using correct mutability modifiers.
    /// # Example:
    /// ```ignore
    /// Input {
    ///     arg0,
    ///     mut arg1,
    ///     arg2
    /// }
    /// ```
    pub fn decomposition_pattern(&self) -> TokenStream2 {
        let args: Vec<_> = self.input_args().collect();
        assert!(
            !args.is_empty(),
            "Can only generate decomposition pattern for when input args are specified."
        );
        let mut fields = TokenStream2::new();
        for arg in args {
            let ArgInfo { mutability, ident, .. } = &arg;
            fields.extend(quote! {
            #mutability #ident,
            });
        }
        quote! {
            Input {
                #fields
            }
        }
    }

    /// Create expression that constructs the struct with references to each variable.
    /// # Example:
    /// ```ignore
    /// Input {
    ///     arg0: &arg0,
    ///     arg1: &arg1,
    ///     arg2: &arg2,
    /// }
    /// ```
    pub fn constructor_expr_ref(&self) -> TokenStream2 {
        let args: Vec<_> = self.input_args().collect();
        assert!(
            !args.is_empty(),
            "Can only generate constructor expression for when input args are specified."
        );
        let mut fields = TokenStream2::new();
        for arg in args {
            let ArgInfo { ident, .. } = &arg;
            fields.extend(quote! {
                #ident: &#ident,
            });
        }
        quote! {
            Input {
                #fields
            }
        }
    }

    /// Create a sequence of arguments that can be used to call the method or the function
    /// of the smart contract.
    ///
    /// # Example:
    /// ```ignore
    /// a, &b, &mut c,
    /// ```
    pub fn arg_list(&self) -> TokenStream2 {
        let mut result = TokenStream2::new();
        for arg in &self.args {
            let ArgInfo { reference, mutability, ident, .. } = &arg;
            result.extend(quote! {
                #reference #mutability #ident,
            });
        }
        result
    }

    /// Create a sequence of patterns and types to be used in the method signature.
    ///
    /// # Example:
    /// ```ignore
    /// a: u64, b: &mut T, ref mut c: Vec<String>,
    /// ```
    pub fn pat_type_list(&self) -> TokenStream2 {
        let mut result = TokenStream2::new();
        for arg in self.input_args() {
            let ArgInfo { original, .. } = &arg;
            result.extend(quote! {
                #original,
            });
        }
        result
    }

    /// Create code that deserializes arguments that were decorated with `#[callback*]`
    pub fn callback_deserialization(&self) -> TokenStream2 {
        self.args
            .iter()
            .filter(|arg| {
                matches!(
                    arg.bindgen_ty,
                    BindgenArgType::Callback {
                        ty: CallbackBindgenArgType::Arg | CallbackBindgenArgType::ResultArg,
                        ..
                    }
                )
            })
            .enumerate()
            .fold(TokenStream2::new(), |acc, (idx, arg)| {
                let idx = idx as u64;
                let ArgInfo { mutability, ident, ty, bindgen_ty, serializer_ty, .. } = arg;
                match &bindgen_ty {
                    BindgenArgType::Callback { ty: CallbackBindgenArgType::Arg, max_bytes } => {
                        let error_msg = format!("Callback computation {idx} was not successful");
                        let mut invocation = deserialize_data(serializer_ty);
                        // A method with no return value replies with no bytes, which JSON cannot
                        // decode as `()`.
                        if matches!(ty, syn::Type::Tuple(tuple) if tuple.elems.is_empty()) {
                            invocation = quote! { if !data.is_empty() { #invocation } };
                        }
                        let max_bytes = max_bytes_or_unlimited(max_bytes);
                        quote! {
                            #acc
                            let #mutability #ident: #ty = {
                                let data = ::near_sdk::env::promise_result_checked(#idx, #max_bytes)
                                    .unwrap_or_else(|_| ::near_sdk::env::panic_str(#error_msg));
                                #invocation
                            };
                        }
                    }
                    BindgenArgType::Callback {
                        ty: CallbackBindgenArgType::ResultArg,
                        max_bytes,
                    } => {
                        let ok_type = if let Some(ok_type) = utils::extract_ok_type(ty) {
                            ok_type
                        } else {
                            return syn::Error::new_spanned(
                                ty,
                                "Function parameters marked with \
                                #[callback_result] should have type Result<T, PromiseError>",
                            )
                            .into_compile_error();
                        };
                        if max_bytes.is_none()
                            && matches!(ok_type, syn::Type::Tuple(tuple) if tuple.elems.is_empty())
                        {
                            // Status only: a limit of 0 reports a reply that has bytes as
                            // `TooLong` without copying it, and any successful reply is `Ok(())`.
                            return quote! {
                                #acc
                                let #mutability #ident: #ty =
                                    match ::near_sdk::env::promise_result_checked(#idx, 0) {
                                        ::std::result::Result::Ok(_)
                                        | ::std::result::Result::Err(::near_sdk::PromiseError::TooLong(_)) => {
                                            ::std::result::Result::Ok(())
                                        }
                                        ::std::result::Result::Err(e) => ::std::result::Result::Err(e),
                                    };
                            };
                        }
                        let max_bytes = max_bytes_or_unlimited(max_bytes);
                        let deserialize = deserialize_data(serializer_ty);
                        let deserialization_tweak = match ok_type {
                            // The unit type in this context is a bit special because functions
                            // without an explicit return type do not serialize their response.
                            // But when someone tries to refer to their callback result with
                            // `#[callback_result]` they specify the callback type as
                            // `Result<(), PromiseError>` which cannot be correctly deserialized from
                            // an empty byte array.
                            //
                            // So instead of going through serde, we consider deserialization to be
                            // successful if the byte array is empty or try the normal
                            // deserialization otherwise.
                            syn::Type::Tuple(type_tuple) if type_tuple.elems.is_empty() => {
                                Some(quote! {
                                    if data.is_empty() {
                                        return ();
                                    }
                                })
                            }
                            _ => None,
                        };
                        let result = quote! {
                            ::near_sdk::env::promise_result_checked(#idx, #max_bytes)
                                .map(|data| {
                                    #deserialization_tweak
                                    #deserialize
                                })
                        };
                        quote! {
                            #acc
                            let #mutability #ident: #ty = #result;
                        }
                    }
                    _ => unreachable!(),
                }
            })
    }

    /// Create code that deserializes arguments that were decorated with `#[callback_vec]`.
    pub fn callback_vec_deserialization(&self) -> TokenStream2 {
        self
            .args
            .iter()
            .filter_map(|arg| {
                let BindgenArgType::Callback { ty: CallbackBindgenArgType::ArgVec, ref max_bytes } = arg.bindgen_ty else {
                    return None;
                };
                Some((arg, max_bytes))
            })
            .fold(TokenStream2::new(), |acc, (arg, max_bytes)| {
                let ArgInfo { mutability, ident, ty, .. } = arg;
                let max_bytes = max_bytes_or_unlimited(max_bytes);
                let invocation = deserialize_data(&arg.serializer_ty);
                quote! {
                    #acc
                    let #mutability #ident: #ty = ::std::iter::Iterator::collect(::std::iter::Iterator::map(
                        0..::near_sdk::env::promise_results_count(),
                        |i| {
                            let data = ::near_sdk::env::promise_result_checked(i, #max_bytes)
                                .unwrap_or_else(|_| ::near_sdk::env::panic_str(&::std::format!("Callback computation {} was not successful", i)));
                            #invocation
                        }));
                }
            })
    }
}

fn max_bytes_or_unlimited(max_bytes: &Option<syn::Expr>) -> TokenStream2 {
    max_bytes.as_ref().map_or_else(|| quote! { usize::MAX }, |max_bytes| quote! { #max_bytes })
}

fn deserialize_data(ty: &SerializerType) -> TokenStream2 {
    match ty {
        SerializerType::JSON => quote! {
            ::near_sdk::serde_json::from_slice(&data)
                .unwrap_or_else(|e| ::near_sdk::env::panic_str(&format!("Failed to deserialize callback using JSON. Error: `{e}`")))
        },
        SerializerType::Borsh => quote! {
            ::near_sdk::borsh::BorshDeserialize::try_from_slice(&data)
                .unwrap_or_else(|e| ::near_sdk::env::panic_str(&format!("Failed to deserialize callback using Borsh. Error: `{e}`")))
        },
    }
}

#[cfg(test)]
mod tests {
    use crate::core_impl::info_extractor::ImplItemMethodInfo;

    #[test]
    fn unbounded_unit_callback_result_reads_status_only() {
        let read = |attr: &str| {
            let method = format!("pub fn method(&self, {attr} x: Result<(), PromiseError>) {{}}");
            let hello = syn::parse_str("Hello").unwrap();
            let info = ImplItemMethodInfo::new(&mut syn::parse_str(&method).unwrap(), None, hello);
            info.unwrap().unwrap().attr_signature_info.callback_deserialization().to_string()
        };
        let unbounded = read("#[callback_result]");
        assert!(unbounded.contains("promise_result_checked (0u64 , 0)"), "{unbounded}");
        assert!(!unbounded.contains("data"), "{unbounded}");
        let bounded = read("#[callback_result(max_bytes = 8)]");
        assert!(bounded.contains("promise_result_checked (0u64 , 8)"), "{bounded}");
        assert!(bounded.contains("if data . is_empty ()"), "{bounded}");
    }

    #[test]
    fn unit_callback_unwrap_accepts_empty_reply() {
        let read = |ty: &str| {
            let method = format!("pub fn method(&self, #[callback_unwrap] x: {ty}) {{}}");
            let hello = syn::parse_str("Hello").unwrap();
            let info = ImplItemMethodInfo::new(&mut syn::parse_str(&method).unwrap(), None, hello);
            info.unwrap().unwrap().attr_signature_info.callback_deserialization().to_string()
        };
        let unit = read("()");
        assert!(unit.contains("if ! data . is_empty ()"), "{unit}");
        let value = read("u8");
        assert!(!value.contains("is_empty"), "{value}");
    }

    #[test]
    fn second_callback_attribute_is_rejected() {
        let mut method = syn::parse_quote! {
            pub fn method(
                &self,
                #[callback_result(max_bytes = 1)]
                #[callback_result]
                x: Result<(), PromiseError>,
            ) {
            }
        };
        let info = ImplItemMethodInfo::new(&mut method, None, syn::parse_quote!(Hello));
        assert!(info.err().unwrap().to_string().contains("only one callback attribute"));
    }
}
