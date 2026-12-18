#[rustversion::stable]
#[test]
fn compilation_tests() {
    let t = trybuild::TestCases::new();
    t.compile_fail("compilation_tests/invalid_arg_pat.rs");
    t.pass("compilation_tests/regular.rs");
    t.pass("compilation_tests/private.rs");
    t.pass("compilation_tests/deny_unknown_arguments.rs");
    t.pass("compilation_tests/trait_impl.rs");
    t.compile_fail("compilation_tests/bad_argument.rs");
    t.pass("compilation_tests/complex.rs");
    t.compile_fail("compilation_tests/impl_generic.rs");
    t.pass("compilation_tests/references.rs");
    t.pass("compilation_tests/init_function.rs");
    t.pass("compilation_tests/init_ignore_state.rs");
    t.pass("compilation_tests/no_default.rs");
    t.pass("compilation_tests/contract_state_no_borsh.rs");
    // TODO: unignore upon resolution of https://github.com/near/near-sdk-rs/issues/1211
    // t.pass("compilation_tests/lifetime_method_result.rs");
    t.pass("compilation_tests/lifetime_method.rs");
    t.pass("compilation_tests/cond_compilation.rs");
    t.compile_fail("compilation_tests/payable_view.rs");
    t.pass("compilation_tests/borsh_storage_key.rs");
    t.pass("compilation_tests/borsh_storage_key_generics.rs");
    t.pass("compilation_tests/function_error.rs");
    t.pass("compilation_tests/enum_near_bindgen.rs");
    t.pass("compilation_tests/schema_derive.rs");

    if rustversion::cfg!(all(since(1.95), before(1.96))) && std::env::consts::OS == "linux" {
        // The compiler error output changes between rustc versions and platforms, so the snapshot
        // only matches the pinned CI toolchain (linux 1.95). When the pin moves, update this range
        // and re-bless the snapshot with `TRYBUILD=overwrite`.
        t.compile_fail("compilation_tests/schema_derive_invalids.rs");
    }
    t.compile_fail("compilation_tests/generic_function.rs");
    t.compile_fail("compilation_tests/generic_const_function.rs");
    t.pass("compilation_tests/self_support.rs");
    t.pass("compilation_tests/private_init_method.rs");
    t.compile_fail("compilation_tests/self_forbidden_in_non_init_fn_return.rs");
    t.compile_fail("compilation_tests/self_forbidden_in_non_init_fn_arg.rs");
    t.pass("compilation_tests/handle_result_alias.rs");
    t.pass("compilation_tests/contract_metadata.rs");
    t.pass("compilation_tests/contract_metadata-no-version-no-link.rs");
    t.compile_fail("compilation_tests/contract_metadata_fn_name.rs");
    t.pass("compilation_tests/contract_metadata_bindgen.rs");
    t.pass("compilation_tests/types.rs");
    t.compile_fail("compilation_tests/state_exists_deprecated.rs");
    t.compile_fail("compilation_tests/nested_near_error.rs");
    t.pass("compilation_tests/allow_attr_forwarding.rs");
    t.pass("compilation_tests/external_call.rs");
    t.compile_fail("compilation_tests/external_call_private.rs");
    t.compile_fail("compilation_tests/external_call_callback.rs");
    t.compile_fail("compilation_tests/external_call_ext_contract.rs");
    t.compile_fail("compilation_tests/external_call_no_ext.rs");
    t.compile_fail("compilation_tests/external_call_init.rs");
    t.compile_fail("compilation_tests/external_call_init_ignore_state.rs");
    t.compile_fail("compilation_tests/external_call_not_pub.rs");
    t.compile_fail("compilation_tests/toolchain_symbol_name.rs");
    t.pass("compilation_tests/toolchain_symbol_allowed.rs");
}
