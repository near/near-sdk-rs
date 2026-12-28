use crate::core_impl::info_extractor::{ImplItemMethodInfo, SerializerType};
use crate::core_impl::{MethodKind, ReturnKind, utils};
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::Receiver;
use syn::ext::IdentExt;

impl ImplItemMethodInfo {
    /// Generate wrapper method for the given method of the contract.
    pub fn method_wrapper(&self) -> TokenStream2 {
        let non_bindgen_attrs = self.non_bindgen_attrs_tokens();

        let ident = &self.attr_signature_info.ident;

        let panic_hook = self.panic_hook_tokens();

        let arg_struct = self.arg_struct_tokens();
        let arg_parsing = self.arg_parsing_tokens();

        let callback_deser = self.attr_signature_info.callback_deserialization();
        let callback_vec_deser = self.attr_signature_info.callback_vec_deserialization();

        let deposit_check = self.deposit_check_tokens();
        let is_private_check = self.private_check_tokens();
        let state_check = self.state_check_tokens();

        let body = match self.attr_signature_info.returns.kind {
            // Extractor errors if Init method doesn't return anything, so we don't need extra check
            // here.
            ReturnKind::Default => self.void_return_body_tokens(),
            ReturnKind::General(_) => self.value_return_body_tokens(),
            ReturnKind::HandlesResult { .. } => self.result_return_body_tokens(),
        };

        quote! {
            #non_bindgen_attrs
            #[cfg(target_arch = "wasm32")]
            #[unsafe(no_mangle)]
            pub extern "C" fn #ident() {
                #panic_hook
                #is_private_check
                #deposit_check
                #arg_struct
                #arg_parsing
                #callback_deser
                #callback_vec_deser
                #state_check
                #body
            }
        }
    }

    fn void_return_body_tokens(&self) -> TokenStream2 {
        let contract_init = self.contract_init_tokens();
        let method_invocation = self.method_invocation_tokens();
        let contract_ser = self.contract_ser_tokens();

        quote! {
            #contract_init
            #method_invocation;
            #contract_ser
        }
    }

    fn value_return_body_tokens(&self) -> TokenStream2 {
        let contract_init = self.contract_init_tokens();
        let method_invocation_with_return = self.method_invocation_with_return_tokens();
        let contract_ser = self.contract_ser_tokens();
        let value_return = self.value_return_tokens();

        quote! {
            #contract_init
            #method_invocation_with_return
            #value_return
            #contract_ser
        }
    }

    fn result_return_body_tokens(&self) -> TokenStream2 {
        let contract_init = self.contract_init_tokens();
        let method_invocation_with_return = self.method_invocation_with_return_tokens();
        let contract_ser = self.contract_ser_tokens();
        let value_return = self.value_return_tokens();
        let result_identifier = self.result_identifier();

        quote! {
            #contract_init
            #method_invocation_with_return
            match #result_identifier {
                ::std::result::Result::Ok(#result_identifier) => {
                    #value_return
                    #contract_ser
                }
                ::std::result::Result::Err(err) => ::near_sdk::FunctionError::panic(&err)
            }
        }
    }

    fn panic_hook_tokens(&self) -> TokenStream2 {
        quote! {
            ::near_sdk::env::setup_panic_hook();
        }
    }

    fn arg_struct_tokens(&self) -> TokenStream2 {
        if self.attr_signature_info.has_input_args() && self.impl_trait.is_none() {
            self.attr_signature_info.input_struct_deser()
        } else {
            quote! {}
        }
    }

    fn arg_parsing_tokens(&self) -> TokenStream2 {
        if self.attr_signature_info.has_input_args() {
            let decomposition = self.attr_signature_info.decomposition_pattern();
            let serializer_invocation = match self.attr_signature_info.input_serializer {
                SerializerType::JSON => quote! {
                    match ::near_sdk::env::input() {
                        Some(input) => match ::near_sdk::serde_json::from_slice(&input) {
                            Ok(deserialized) => deserialized,
                            Err(e) => {
                                ::near_sdk::env::panic_str(&format!("Failed to deserialize input from JSON. Error: `{e}`"));
                            }
                        },
                        None => ::near_sdk::env::panic_str("Expected input since method has arguments.")
                    };
                },
                SerializerType::Borsh => quote! {
                    match ::near_sdk::env::input() {
                        Some(input) => match ::near_sdk::borsh::BorshDeserialize::try_from_slice(&input) {
                            Ok(deserialized) => deserialized,
                            Err(e) => {
                                ::near_sdk::env::panic_str(&format!("Failed to deserialize input from Borsh. Error: `{e}`"));
                            }
                        },
                        None => ::near_sdk::env::panic_str("Expected input since method has arguments.")
                    };
                },
            };
            if self.impl_trait.is_some() {
                // A block keeps the `Input` struct from shadowing names in the trait path.
                let arg_struct = self.attr_signature_info.input_struct_deser();
                let mutability = self.attr_signature_info.input_args().map(|arg| &arg.mutability);
                let ident: Vec<_> =
                    self.attr_signature_info.input_args().map(|arg| &arg.ident).collect();
                return quote! {
                    let (#(#mutability #ident,)*) = {
                        #arg_struct
                        let input: Input = #serializer_invocation ;
                        (#(input.#ident,)*)
                    };
                };
            }
            quote! {
                let #decomposition : Input = #serializer_invocation ;
            }
        } else {
            quote! {}
        }
    }

    fn deposit_check_tokens(&self) -> TokenStream2 {
        use MethodKind::*;

        let reject_deposit_code = || {
            // If method is not payable, do a check to make sure that it doesn't consume deposit
            let error =
                format!("Method {} doesn't accept deposit", self.attr_signature_info.ident.unraw());
            quote! {
                if ::near_sdk::env::attached_deposit().as_yoctonear() != 0 {
                    ::near_sdk::env::panic_str(#error);
                }
            }
        };

        match &self.attr_signature_info.method_kind {
            Call(call_method) => {
                if !call_method.is_payable {
                    reject_deposit_code()
                } else {
                    quote! {}
                }
            }

            Init(init_method) => {
                if !init_method.is_payable {
                    reject_deposit_code()
                } else {
                    quote! {}
                }
            }

            View(_) => quote! {},
        }
    }

    fn private_check_tokens(&self) -> TokenStream2 {
        if self.attr_signature_info.is_private() {
            let error = format!("Method {} is private", self.attr_signature_info.ident.unraw());
            quote! {
                if ::near_sdk::env::current_account_id() != ::near_sdk::env::predecessor_account_id() {
                    ::near_sdk::env::panic_str(#error);
                }
            }
        } else {
            quote! {}
        }
    }

    fn state_check_tokens(&self) -> TokenStream2 {
        use MethodKind::*;

        // The purpose of the state check is to prevent the contract from being initialized twice,
        // so it's not applicable to Call and View methods.
        match &self.attr_signature_info.method_kind {
            Call(_) => quote! {},

            Init(init_method) => {
                if !init_method.ignores_state {
                    let struct_type = &self.struct_type;
                    quote! {
                        if <#struct_type as ::near_sdk::state::ContractState>::state_exists() {
                            ::near_sdk::env::panic_str("The contract has already been initialized");
                        }
                    }
                } else {
                    quote! {}
                }
            }

            View(_) => quote! {},
        }
    }

    fn contract_init_tokens(&self) -> TokenStream2 {
        use MethodKind::*;

        let struct_type = &self.struct_type;
        let method_fqdn = self.method_fqdn();
        let arg_list = self.attr_signature_info.arg_list();

        let contract_deser = |receiver: &Receiver| {
            let mutability = receiver.mutability;

            quote! {
                let #mutability contract = <#struct_type as ::near_sdk::state::ContractState>::state_read().unwrap_or_default();
            }
        };

        // In Call and View methods, the contract is deserialized from the state.
        // In Init methods the contract is created with the constructor.
        match &self.attr_signature_info.method_kind {
            Call(call_method) => {
                if let Some(receiver) = &call_method.receiver {
                    contract_deser(receiver)
                } else {
                    quote! {}
                }
            }

            Init(_) => quote! {
                let contract = #method_fqdn(#arg_list);
            },

            View(view_method) => {
                if let Some(receiver) = &view_method.receiver {
                    // A default-built state is not dropped: the writes it has pending would
                    // fail a view call.
                    if let Some(contract) = self.public_ref_receiver() {
                        return quote! {
                            let #contract = <#struct_type as ::near_sdk::state::ContractState>::state_read().ok_or_else(|| {
                                ::std::mem::ManuallyDrop::new(<#struct_type as ::std::default::Default>::default())
                            });
                            let #contract = match &#contract {
                                Ok(state) => state,
                                Err(state) => &**state,
                            };
                        };
                    }
                    contract_deser(receiver)
                } else {
                    quote! {}
                }
            }
        }
    }

    /// The receiver of a public `&self` method. No argument name can shadow it.
    fn public_ref_receiver(&self) -> Option<syn::Ident> {
        match &self.attr_signature_info.method_kind {
            MethodKind::View(method)
                if !method.is_private && method.receiver.as_ref()?.reference.is_some() =>
            {
                Some(syn::Ident::new("contract", proc_macro2::Span::mixed_site()))
            }
            _ => None,
        }
    }

    fn contract_ser_tokens(&self) -> TokenStream2 {
        use MethodKind::*;

        let contract_ser = || {
            let struct_type = &self.struct_type;
            quote! {
                <#struct_type as ::near_sdk::state::ContractState>::__near_state_write_and_drop(contract);
            }
        };

        match &self.attr_signature_info.method_kind {
            Call(call_method) => {
                if call_method.receiver.is_some() {
                    contract_ser()
                } else {
                    quote! {}
                }
            }

            Init(_) => contract_ser(),

            // View methods don't update the state.
            View(_) => quote! {},
        }
    }

    fn method_fqdn(&self) -> TokenStream2 {
        let ident = &self.attr_signature_info.ident;
        let struct_type = &self.struct_type;

        if let Some(impl_trait) = &self.impl_trait {
            // The wrapper is a free function, where `Self` in the trait path names nothing.
            let impl_trait =
                utils::sanitize_self(&syn::parse_quote!(#impl_trait), &quote!(#struct_type))
                    .map_or_else(syn::Error::into_compile_error, |trait_ty| {
                        let ty = trait_ty.ty;
                        quote!(#ty)
                    });
            quote! {
                <#struct_type as #impl_trait>::#ident
            }
        } else {
            quote! {
                #struct_type::#ident
            }
        }
    }

    fn method_invocation_tokens(&self) -> TokenStream2 {
        use MethodKind::*;

        let arg_list = self.attr_signature_info.arg_list();
        let method_fqdn = self.method_fqdn();

        let method_invocation = |receiver: &Receiver| {
            if receiver.reference.is_some() {
                let mutability = receiver.mutability;
                let contract = self.public_ref_receiver();
                let contract = contract
                    .unwrap_or_else(|| syn::Ident::new("contract", proc_macro2::Span::call_site()));
                quote! {
                    #method_fqdn(&#mutability #contract, #arg_list)
                }
            } else {
                quote! {
                    #method_fqdn(contract, #arg_list)
                }
            }
        };

        let static_invocation = || {
            quote! {
                #method_fqdn(#arg_list)
            }
        };

        match &self.attr_signature_info.method_kind {
            Call(call_method) => {
                if let Some(receiver) = call_method.receiver.as_ref() {
                    method_invocation(receiver)
                } else {
                    static_invocation()
                }
            }

            // The method invocation in Init methods is done in contract initialization.
            Init(_) => quote! {},

            View(view_method) => {
                if let Some(receiver) = view_method.receiver.as_ref() {
                    method_invocation(receiver)
                } else {
                    static_invocation()
                }
            }
        }
    }

    fn method_invocation_with_return_tokens(&self) -> TokenStream2 {
        use MethodKind::*;

        let method_invocation = self.method_invocation_tokens();

        match &self.attr_signature_info.method_kind {
            Call(_) => quote! {
                let result = #method_invocation;
            },

            // The method invocation in Init methods is done in contract initialization.
            Init(_) => quote! {},

            View(_) => quote! {
                let result = #method_invocation;
            },
        }
    }

    fn value_ser_tokens(&self) -> TokenStream2 {
        use MethodKind::*;

        let value_ser = |result_serializer: &SerializerType| match result_serializer {
            SerializerType::JSON => quote! {
                let result = match near_sdk::serde_json::to_vec(&result) {
                    Ok(v) => v,
                    Err(_) => ::near_sdk::env::panic_str("Failed to serialize the return value using JSON."),
                };
            },
            SerializerType::Borsh => quote! {
                let result = match near_sdk::borsh::to_vec(&result) {
                    Ok(v) => v,
                    Err(_) => ::near_sdk::env::panic_str("Failed to serialize the return value using Borsh."),
                };
            },
        };

        match &self.attr_signature_info.method_kind {
            Call(call_method) => value_ser(&call_method.result_serializer),

            // There is no value returned on init, only the newly created contract is written to the
            // state.
            Init(_) => quote! {},

            View(view_method) => value_ser(&view_method.result_serializer),
        }
    }

    fn value_return_tokens(&self) -> TokenStream2 {
        use MethodKind::*;

        let value_ser = self.value_ser_tokens();
        let value_return = || {
            quote! {
                #value_ser
                ::near_sdk::env::value_return(&result);
            }
        };

        match &self.attr_signature_info.method_kind {
            // A generated state impl drops the returned value before the state is written.
            Call(call_method) if call_method.receiver.is_some() => {
                let value_return = value_return();
                let state = &self.struct_type;
                let state = quote! { <#state as ::near_sdk::state::ContractState> };
                quote! {
                    { #value_return }
                    if #state::__NEAR_WRITE_STATE_AFTER_DROP {
                        let _result = result;
                    } else {
                        #state::state_write(&contract);
                        return;
                    }
                }
            }
            Call(_) => value_return(),

            // There is no value returned on init, only the newly created contract is written to the
            // state.
            Init(_) => quote! {},

            View(_) => value_return(),
        }
    }

    fn result_identifier(&self) -> TokenStream2 {
        use MethodKind::*;

        match &self.attr_signature_info.method_kind {
            Call(_) => quote! {
                result
            },

            // In Init methods the Result is the contract.
            Init(_) => quote! {
                contract
            },

            View(_) => quote! {
                result
            },
        }
    }

    fn non_bindgen_attrs_tokens(&self) -> TokenStream2 {
        self.attr_signature_info
            .non_bindgen_attrs
            .iter()
            // `#[inline]` (and its `always`/`never` variants) is ignored by rustc on the
            // generated `#[no_mangle] extern "C"` wrapper and triggers the
            // `unused_attributes` lint ("`#[inline]` is ignored on externally exported
            // functions") when the contract is built for wasm32. The attribute is still
            // forwarded to the original method, where it has its intended effect, so it is
            // safe to drop it here.
            .filter(|attr| !attr.path().is_ident("inline"))
            .fold(TokenStream2::new(), |acc, value| {
                quote! {
                    #acc
                    #value
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use crate::core_impl::info_extractor::ImplItemMethodInfo;

    #[test]
    fn trait_init_is_called_through_the_trait() {
        let mut method = syn::parse_quote! {
            #[init]
            fn new(k: u64) -> Self { todo!() }
        };
        let impl_trait = syn::parse_quote!(Build<Self>);
        let info = ImplItemMethodInfo::new(&mut method, Some(impl_trait), syn::parse_quote!(Hello));
        let wrapper: syn::ItemFn = syn::parse2(info.unwrap().unwrap().method_wrapper()).unwrap();
        let stmts = &wrapper.block.stmts;
        assert!(stmts.iter().all(|stmt| !matches!(stmt, syn::Stmt::Item(_))));
        let wrapper = quote::quote!(#wrapper).to_string();
        assert!(
            wrapper.contains("let contract = < Hello as Build < Hello > > :: new (k"),
            "{wrapper}"
        );
    }
}
