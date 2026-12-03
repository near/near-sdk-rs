/// `0u` followed by the 32-byte hash in lowercase Crockford base32: 52 symbols, most significant
/// bit first, 5 bits per symbol, the last symbol carrying one data bit and four zero bits. Same as
/// nearcore's 0u encoder.
#[allow(unused)]
pub fn universal_account_id_from_hash(hash: &[u8; 32]) -> near_account_id::AccountId {
    const ALPHABET: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";

    let mut id = String::with_capacity(54);
    id.push_str("0u");
    let (mut buffer, mut bits) = (0u32, 0u32);
    for &byte in hash {
        buffer = (buffer << 8) | u32::from(byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            id.push(char::from(ALPHABET[((buffer >> bits) & 0x1f) as usize]));
        }
        buffer &= (1 << bits) - 1;
    }
    // 256 bits leave 1 over: pad it with 4 zero bits into a final symbol.
    id.push(char::from(ALPHABET[((buffer << (5 - bits)) & 0x1f) as usize]));

    id.parse().expect("`0u` + 52 lowercase base32 symbols is a valid account id")
}

#[cfg(test)]
mod tests {
    use super::*;
    use near_account_id::AccountId;

    /// Known-answer vectors from nearcore's `universal_account_id.rs`.
    #[cfg(feature = "borsh")]
    const UAID_KATS: &[([u8; 32], &str)] = &[
        ([0x00; 32], "0u0000000000000000000000000000000000000000000000000000"),
        ([0xff; 32], "0uzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzg"),
        (
            [
                0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d,
                0x0e, 0x0f, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1b,
                0x1c, 0x1d, 0x1e, 0x1f,
            ],
            "0u000g40r40m30e209185gr38e1w8124gk2gahc5rr34d1p70x3rfg",
        ),
        (
            [
                0x00, 0x07, 0x0e, 0x15, 0x1c, 0x23, 0x2a, 0x31, 0x38, 0x3f, 0x46, 0x4d, 0x54, 0x5b,
                0x62, 0x69, 0x70, 0x77, 0x7e, 0x85, 0x8c, 0x93, 0x9a, 0xa1, 0xa8, 0xaf, 0xb6, 0xbd,
                0xc4, 0xcb, 0xd2, 0xd9,
            ],
            "0u003gw58w4cn32e1z8s6n8pv2d5r7ezm5hj9sn8d8nyvbvh6btbcg",
        ),
    ];

    /// The id is consensus-critical, so the encoder is pinned to nearcore's own vectors.
    #[test]
    #[cfg(feature = "borsh")]
    fn encoder_matches_nearcore_known_answers() {
        for (hash, expected) in UAID_KATS {
            let account_id = universal_account_id_from_hash(hash);
            assert_eq!(account_id.as_str(), *expected);
            assert_eq!(account_id.len(), 54);
            assert_eq!(account_id, expected.parse::<AccountId>().unwrap());
            assert_eq!(
                account_id.get_account_type(),
                near_account_id::AccountType::UniversalAccount
            );
        }
    }

    /// Differential check against nearcore's encoder over 2048 pseudo-random hashes.
    #[test]
    #[cfg(all(feature = "borsh", feature = "near-primitives-interop"))]
    fn encoder_matches_nearcore_encoder() {
        use near_digest::Digest;

        for i in 0u32..2048 {
            let hash: [u8; 32] = near_digest::sha3::Sha3_256::digest(i.to_le_bytes()).into();
            assert_eq!(
                universal_account_id_from_hash(&hash).as_str(),
                near_primitives_core::universal_account_id::encode_universal_account_id(&hash)
                    .as_str()
            );
        }
    }
}
