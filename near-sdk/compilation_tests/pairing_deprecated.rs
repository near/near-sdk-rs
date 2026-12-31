#![deny(deprecated)]

fn main() {
    near_sdk::env::alt_bn128_pairing_check([]);
    near_sdk::env::bls12381_pairing_check([]);
    let _ = near_sdk::bls12381::pairing_check(&[]);
    unsafe { near_sdk::sys::bls12381_pairing_check(0, 0) };
}
