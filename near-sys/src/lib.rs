#![no_std]

// `C-unwind`: off wasm32 these resolve to the near-sdk unit-test mock, whose host calls panic
// (and the test may catch the unwind). Unwinding out of an `extern "C"` declaration is UB
// (Miri flags it). On wasm32 contracts build with `panic = "abort"`, so this is the same ABI
// there.
#[cfg_attr(target_arch = "wasm32", link(wasm_import_module = "env"))]
unsafe extern "C-unwind" {
    // #############
    // # Registers #
    // #############
    pub fn read_register(register_id: u64, ptr: u64);
    pub fn register_len(register_id: u64) -> u64;
    pub fn write_register(register_id: u64, data_len: u64, data_ptr: u64);
    // ###############
    // # Context API #
    // ###############
    pub fn current_account_id(register_id: u64);
    #[cfg(feature = "deterministic-account-ids")]
    pub fn current_contract_code(register_id: u64) -> u64;
    pub fn refund_to_account_id(register_id: u64);
    pub fn signer_account_id(register_id: u64);
    pub fn signer_account_pk(register_id: u64);
    pub fn predecessor_account_id(register_id: u64);
    pub fn input(register_id: u64);
    pub fn chain_id(register_id: u64);
    pub fn block_index() -> u64;
    pub fn block_timestamp() -> u64;
    pub fn epoch_height() -> u64;
    pub fn storage_usage() -> u64;
    // #################
    // # Economics API #
    // #################
    pub fn account_balance(balance_ptr: u64);
    pub fn account_locked_balance(balance_ptr: u64);
    pub fn attached_deposit(balance_ptr: u64);
    pub fn prepaid_gas() -> u64;
    pub fn used_gas() -> u64;
    // ############
    // # Math API #
    // ############
    pub fn random_seed(register_id: u64);
    pub fn sha256(value_len: u64, value_ptr: u64, register_id: u64);
    pub fn keccak256(value_len: u64, value_ptr: u64, register_id: u64);
    pub fn keccak512(value_len: u64, value_ptr: u64, register_id: u64);
    pub fn sha3_256(value_len: u64, value_ptr: u64, register_id: u64);
    pub fn sha3_384(value_len: u64, value_ptr: u64, register_id: u64);
    pub fn sha3_512(value_len: u64, value_ptr: u64, register_id: u64);
    pub fn ripemd160(value_len: u64, value_ptr: u64, register_id: u64);
    pub fn ecrecover(
        hash_len: u64,
        hash_ptr: u64,
        sig_len: u64,
        sig_ptr: u64,
        v: u64,
        malleability_flag: u64,
        register_id: u64,
    ) -> u64;
    pub fn ed25519_verify(
        sig_len: u64,
        sig_ptr: u64,
        msg_len: u64,
        msg_ptr: u64,
        pub_key_len: u64,
        pub_key_ptr: u64,
    ) -> u64;
    pub fn p256_verify(
        sig_len: u64,
        sig_ptr: u64,
        msg_len: u64,
        msg_ptr: u64,
        pub_key_len: u64,
        pub_key_ptr: u64,
    ) -> u64;
    pub fn ml_dsa_verify(
        sig_len: u64,
        sig_ptr: u64,
        msg_len: u64,
        msg_ptr: u64,
        pub_key_len: u64,
        pub_key_ptr: u64,
    ) -> u64;
    // #####################
    // # Miscellaneous API #
    // #####################
    pub fn value_return(value_len: u64, value_ptr: u64);
    pub fn panic() -> !;
    pub fn panic_utf8(len: u64, ptr: u64) -> !;
    pub fn log_utf8(len: u64, ptr: u64);
    pub fn log_utf16(len: u64, ptr: u64);
    pub fn abort(msg_ptr: u32, filename_ptr: u32, line: u32, col: u32) -> !;
    // ################
    // # Promises API #
    // ################
    pub fn promise_create(
        account_id_len: u64,
        account_id_ptr: u64,
        function_name_len: u64,
        function_name_ptr: u64,
        arguments_len: u64,
        arguments_ptr: u64,
        amount_ptr: u64,
        gas: u64,
    ) -> u64;
    pub fn promise_then(
        promise_index: u64,
        account_id_len: u64,
        account_id_ptr: u64,
        function_name_len: u64,
        function_name_ptr: u64,
        arguments_len: u64,
        arguments_ptr: u64,
        amount_ptr: u64,
        gas: u64,
    ) -> u64;
    pub fn promise_and(promise_idx_ptr: u64, promise_idx_count: u64) -> u64;
    pub fn promise_batch_create(account_id_len: u64, account_id_ptr: u64) -> u64;
    pub fn promise_batch_then(promise_index: u64, account_id_len: u64, account_id_ptr: u64) -> u64;
    // #######################
    // # Promise API actions #
    // #######################
    pub fn promise_set_refund_to(promise_index: u64, account_id_len: u64, account_id_ptr: u64);
    #[cfg(feature = "deterministic-account-ids")]
    pub fn promise_batch_action_state_init(
        promise_index: u64,
        code_len: u64,
        code_ptr: u64,
        amount_ptr: u64,
    ) -> u64;
    #[cfg(feature = "deterministic-account-ids")]
    pub fn promise_batch_action_state_init_by_account_id(
        promise_index: u64,
        account_id_len: u64,
        account_id_ptr: u64,
        amount_ptr: u64,
    ) -> u64;
    #[cfg(feature = "deterministic-account-ids")]
    pub fn set_state_init_data_entry(
        promise_index: u64,
        action_index: u64,
        key_len: u64,
        key_ptr: u64,
        value_len: u64,
        value_ptr: u64,
    );
    pub fn promise_batch_action_create_account(promise_index: u64);
    pub fn promise_batch_action_deploy_contract(promise_index: u64, code_len: u64, code_ptr: u64);
    pub fn promise_batch_action_function_call(
        promise_index: u64,
        function_name_len: u64,
        function_name_ptr: u64,
        arguments_len: u64,
        arguments_ptr: u64,
        amount_ptr: u64,
        gas: u64,
    );
    pub fn promise_batch_action_function_call_weight(
        promise_index: u64,
        function_name_len: u64,
        function_name_ptr: u64,
        arguments_len: u64,
        arguments_ptr: u64,
        amount_ptr: u64,
        gas: u64,
        weight: u64,
    );
    pub fn promise_batch_action_transfer(promise_index: u64, amount_ptr: u64);
    pub fn promise_batch_action_stake(
        promise_index: u64,
        amount_ptr: u64,
        public_key_len: u64,
        public_key_ptr: u64,
    );
    pub fn promise_batch_action_add_key_with_full_access(
        promise_index: u64,
        public_key_len: u64,
        public_key_ptr: u64,
        nonce: u64,
    );
    pub fn promise_batch_action_add_key_with_function_call(
        promise_index: u64,
        public_key_len: u64,
        public_key_ptr: u64,
        nonce: u64,
        allowance_ptr: u64,
        receiver_id_len: u64,
        receiver_id_ptr: u64,
        function_names_len: u64,
        function_names_ptr: u64,
    );
    pub fn promise_batch_action_transfer_to_gas_key(
        promise_index: u64,
        public_key_len: u64,
        public_key_ptr: u64,
        amount_ptr: u64,
    );
    pub fn promise_batch_action_add_gas_key_with_full_access(
        promise_index: u64,
        public_key_len: u64,
        public_key_ptr: u64,
        num_nonces: u64,
    );
    pub fn promise_batch_action_add_gas_key_with_function_call(
        promise_index: u64,
        public_key_len: u64,
        public_key_ptr: u64,
        num_nonces: u64,
        allowance_ptr: u64,
        receiver_id_len: u64,
        receiver_id_ptr: u64,
        method_names_len: u64,
        method_names_ptr: u64,
    );
    pub fn promise_batch_action_delete_key(
        promise_index: u64,
        public_key_len: u64,
        public_key_ptr: u64,
    );
    pub fn promise_batch_action_delete_account(
        promise_index: u64,
        beneficiary_id_len: u64,
        beneficiary_id_ptr: u64,
    );
    // #########################
    // # Global Contract API   #
    // #########################
    pub fn promise_batch_action_deploy_global_contract(
        promise_index: u64,
        code_len: u64,
        code_ptr: u64,
    );
    pub fn promise_batch_action_deploy_global_contract_by_account_id(
        promise_index: u64,
        code_len: u64,
        code_ptr: u64,
    );
    pub fn promise_batch_action_use_global_contract(
        promise_index: u64,
        code_hash_len: u64,
        code_hash_ptr: u64,
    );
    pub fn promise_batch_action_use_global_contract_by_account_id(
        promise_index: u64,
        account_id_len: u64,
        account_id_ptr: u64,
    );
    // ##########################
    // # Universal Accounts API #
    // ##########################
    #[cfg(feature = "universal-accounts")]
    pub fn universal_state_init_to_account_id(
        state_init_len: u64,
        state_init_ptr: u64,
        register_id: u64,
    ) -> u64;
    #[cfg(feature = "universal-accounts")]
    pub fn promise_batch_action_universal_state_init(
        promise_index: u64,
        state_init_len: u64,
        state_init_ptr: u64,
        amount_ptr: u64,
    );
    pub fn promise_yield_create(
        function_name_len: u64,
        function_name_ptr: u64,
        arguments_len: u64,
        arguments_ptr: u64,
        gas: u64,
        gas_weight: u64,
        register_id: u64,
    ) -> u64;
    pub fn promise_yield_resume(
        data_id_len: u64,
        data_id_ptr: u64,
        payload_len: u64,
        payload_ptr: u64,
    ) -> u32;
    pub fn promise_yield_create_with_id(
        function_name_len: u64,
        function_name_ptr: u64,
        arguments_len: u64,
        arguments_ptr: u64,
        amount_ptr: u64,
        gas: u64,
        gas_weight: u64,
        yield_id_len: u64,
        yield_id_ptr: u64,
    ) -> u64;
    pub fn promise_yield_resume_with_yield_id(
        yield_id_len: u64,
        yield_id_ptr: u64,
        payload_len: u64,
        payload_ptr: u64,
    ) -> u32;
    // #######################
    // # Promise API results #
    // #######################
    pub fn promise_results_count() -> u64;
    pub fn promise_result(result_idx: u64, register_id: u64) -> u64;
    pub fn promise_return(promise_id: u64);
    // ###############
    // # Storage API #
    // ###############
    pub fn storage_write(
        key_len: u64,
        key_ptr: u64,
        value_len: u64,
        value_ptr: u64,
        register_id: u64,
    ) -> u64;
    pub fn storage_read(key_len: u64, key_ptr: u64, register_id: u64) -> u64;
    pub fn storage_remove(key_len: u64, key_ptr: u64, register_id: u64) -> u64;
    pub fn storage_has_key(key_len: u64, key_ptr: u64) -> u64;
    pub fn storage_iter_prefix(prefix_len: u64, prefix_ptr: u64) -> u64;
    pub fn storage_iter_range(start_len: u64, start_ptr: u64, end_len: u64, end_ptr: u64) -> u64;
    pub fn storage_iter_next(iterator_id: u64, key_register_id: u64, value_register_id: u64)
    -> u64;
    // ###############
    // # Validator API #
    // ###############
    pub fn validator_stake(account_id_len: u64, account_id_ptr: u64, stake_ptr: u64);
    pub fn validator_total_stake(stake_ptr: u64);
    // #############
    // # Alt BN128 #
    // #############
    #[deprecated(
        note = "BN254 is a pairing curve, and NIST and NSA advise mitigating pairing-based cryptography immediately: https://www.nist.gov/news-events/news/2026/12/usg-follow-joint-statement-post-quantum-cryptography"
    )]
    pub fn alt_bn128_g1_multiexp(value_len: u64, value_ptr: u64, register_id: u64);
    #[deprecated(
        note = "BN254 is a pairing curve, and NIST and NSA advise mitigating pairing-based cryptography immediately: https://www.nist.gov/news-events/news/2026/12/usg-follow-joint-statement-post-quantum-cryptography"
    )]
    pub fn alt_bn128_g1_sum(value_len: u64, value_ptr: u64, register_id: u64);
    #[deprecated(
        note = "BN254 is a pairing curve, and NIST and NSA advise mitigating pairing-based cryptography immediately: https://www.nist.gov/news-events/news/2026/12/usg-follow-joint-statement-post-quantum-cryptography"
    )]
    pub fn alt_bn128_pairing_check(value_len: u64, value_ptr: u64) -> u64;

    // #############
    // # BLS12-381 #
    // #############
    #[deprecated(
        note = "BLS12-381 is a pairing curve, and NIST and NSA advise mitigating pairing-based cryptography immediately: https://www.nist.gov/news-events/news/2026/12/usg-follow-joint-statement-post-quantum-cryptography"
    )]
    pub fn bls12381_p1_sum(value_len: u64, value_ptr: u64, register_id: u64) -> u64;
    #[deprecated(
        note = "BLS12-381 is a pairing curve, and NIST and NSA advise mitigating pairing-based cryptography immediately: https://www.nist.gov/news-events/news/2026/12/usg-follow-joint-statement-post-quantum-cryptography"
    )]
    pub fn bls12381_p2_sum(value_len: u64, value_ptr: u64, register_id: u64) -> u64;
    #[deprecated(
        note = "BLS12-381 is a pairing curve, and NIST and NSA advise mitigating pairing-based cryptography immediately: https://www.nist.gov/news-events/news/2026/12/usg-follow-joint-statement-post-quantum-cryptography"
    )]
    pub fn bls12381_g1_multiexp(value_len: u64, value_ptr: u64, register_id: u64) -> u64;
    #[deprecated(
        note = "BLS12-381 is a pairing curve, and NIST and NSA advise mitigating pairing-based cryptography immediately: https://www.nist.gov/news-events/news/2026/12/usg-follow-joint-statement-post-quantum-cryptography"
    )]
    pub fn bls12381_g2_multiexp(value_len: u64, value_ptr: u64, register_id: u64) -> u64;
    #[deprecated(
        note = "BLS12-381 is a pairing curve, and NIST and NSA advise mitigating pairing-based cryptography immediately: https://www.nist.gov/news-events/news/2026/12/usg-follow-joint-statement-post-quantum-cryptography"
    )]
    pub fn bls12381_map_fp_to_g1(value_len: u64, value_ptr: u64, register_id: u64) -> u64;
    #[deprecated(
        note = "BLS12-381 is a pairing curve, and NIST and NSA advise mitigating pairing-based cryptography immediately: https://www.nist.gov/news-events/news/2026/12/usg-follow-joint-statement-post-quantum-cryptography"
    )]
    pub fn bls12381_map_fp2_to_g2(value_len: u64, value_ptr: u64, register_id: u64) -> u64;
    #[deprecated(
        note = "BLS12-381 is a pairing curve, and NIST and NSA advise mitigating pairing-based cryptography immediately: https://www.nist.gov/news-events/news/2026/12/usg-follow-joint-statement-post-quantum-cryptography"
    )]
    pub fn bls12381_pairing_check(value_len: u64, value_ptr: u64) -> u64;
    #[deprecated(
        note = "BLS12-381 is a pairing curve, and NIST and NSA advise mitigating pairing-based cryptography immediately: https://www.nist.gov/news-events/news/2026/12/usg-follow-joint-statement-post-quantum-cryptography"
    )]
    pub fn bls12381_p1_decompress(value_len: u64, value_ptr: u64, register_id: u64) -> u64;
    #[deprecated(
        note = "BLS12-381 is a pairing curve, and NIST and NSA advise mitigating pairing-based cryptography immediately: https://www.nist.gov/news-events/news/2026/12/usg-follow-joint-statement-post-quantum-cryptography"
    )]
    pub fn bls12381_p2_decompress(value_len: u64, value_ptr: u64, register_id: u64) -> u64;
}

/// Alias for [`block_index`] function. Returns the height of the current block.
///
/// # Safety
///
/// This function relies on the external implementation of [`block_index`].
#[inline]
pub unsafe fn block_height() -> u64 {
    unsafe { block_index() }
}
