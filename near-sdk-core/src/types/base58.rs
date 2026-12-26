//! Base58 (Bitcoin alphabet) codec for the string form of [`PublicKey`](super::PublicKey),
//! [`PublicKeyHandle`](super::PublicKeyHandle) and
//! [`Base58CryptoHash`](crate::json_types::Base58CryptoHash).
//!
//! Base58 is a radix conversion, so both directions take time quadratic in the length. `bs58`
//! moves one digit and one byte per step, which costs about 55 TGas to parse a 1952-byte
//! ML-DSA-65 key in a contract and 60 TGas to print it. This codec keeps the number in `u32`
//! limbs and folds five digits (decode) or four bytes (encode) into each pass, so wasm does one
//! `u64` multiply-add per limb where `bs58` does about twenty: under 3 TGas for the same key.
//!
//! Output, including every error value, is byte-identical to `bs58` 0.5. The SDK doesn't call
//! `bs58` itself, which also keeps its ~3 KB of code out of contracts.

use bs58::decode::Error;

const ALPHABET: &[u8; 58] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";

/// Digit value of each ASCII byte, `0xFF` for bytes outside the alphabet.
const DIGITS: [u8; 128] = {
    let mut table = [0xFF; 128];
    let mut i = 0;
    while i < ALPHABET.len() {
        table[ALPHABET[i] as usize] = i as u8;
        i += 1;
    }
    table
};

/// `58^k` for `k` in `0..=5`. `58^5 = 656_356_768 < 2^32`, so a limb in this base fits a `u32`.
const POW58: [u64; 6] = [1, 58, 3_364, 195_112, 11_316_496, 656_356_768];
const BASE58_LIMB: u64 = POW58[5];

fn digit(c: u8, index: usize) -> Result<u64, Error> {
    if c > 127 {
        return Err(Error::NonAsciiCharacter { index });
    }
    match DIGITS[c as usize] {
        0xFF => Err(Error::InvalidCharacter { character: c as char, index }),
        d => Ok(d.into()),
    }
}

/// Decodes `input`, returning the same bytes or error as `bs58::decode(input).into_vec()`.
///
/// Test-only: an unbounded decode takes time quadratic in the input length, so parsers use
/// [`decode_bounded`] with the size they expect.
#[cfg(test)]
pub(crate) fn decode(input: &str) -> Result<Vec<u8>, Error> {
    decode_bytes(input.as_bytes(), usize::MAX)
}

/// Decodes `input` into at most `max_len` bytes, returning the same bytes or error as
/// `bs58::decode(input).onto(&mut [0u8; max_len])`.
pub(crate) fn decode_bounded(input: &str, max_len: usize) -> Result<Vec<u8>, Error> {
    decode_bytes(input.as_bytes(), max_len)
}

/// Like `bs58`, stops at whichever comes first: an invalid character, or a digit that makes the
/// number longer than `max_len` bytes. Leading '1's add their zero bytes only after the last digit.
fn decode_bytes(input: &[u8], max_len: usize) -> Result<Vec<u8>, Error> {
    // Each leading '1' is a leading zero byte; the rest is one big-endian base-58 number.
    let zeros = input.iter().take_while(|&&c| c == b'1').count();
    let rest = &input[zeros..];

    // Any `limit` digits make a number longer than `max_len` bytes, since
    // `58^(limit - 1) >= 256^max_len` (log(256) / log(58) < 1.37). `bs58` has given up by then.
    let limit = max_len.checked_mul(137).map_or(usize::MAX, |n| n / 100 + 2);
    let rest = &rest[..rest.len().min(limit)];

    let limbs = match decode_limbs(rest, zeros) {
        Ok(limbs) => limbs,
        Err(e @ (Error::InvalidCharacter { index, .. } | Error::NonAsciiCharacter { index })) => {
            // `bs58` reports the character only if the digits before it fit. `d` digits never
            // take more than `d` bytes.
            let digits = &rest[..index - zeros];
            let overflow = digits.len() > max_len
                && decode_limbs(digits, zeros).is_ok_and(|limbs| byte_len(&limbs) > max_len);
            return Err(if overflow { Error::BufferTooSmall } else { e });
        }
        Err(e) => return Err(e),
    };
    let len = byte_len(&limbs);
    if len > max_len || zeros > max_len - len {
        return Err(Error::BufferTooSmall);
    }

    let mut out = Vec::with_capacity(zeros + limbs.len() * 4);
    out.resize(zeros, 0);
    // The top limb is nonzero (it was only pushed for a nonzero carry); drop its leading zeros.
    if let Some((top, low)) = limbs.split_last() {
        let top = top.to_be_bytes();
        let skip = top.iter().take_while(|&&b| b == 0).count();
        out.extend_from_slice(&top[skip..]);
        for limb in low.iter().rev() {
            out.extend_from_slice(&limb.to_be_bytes());
        }
    }
    Ok(out)
}

/// The base-58 `digits` as little-endian base-2^32 limbs, with no leading zero limb. `offset` is
/// the index of the first digit in the input, for errors.
fn decode_limbs(digits: &[u8], offset: usize) -> Result<Vec<u32>, Error> {
    // A digit carries log2(58)/32 ~= 0.183 limbs.
    let mut limbs: Vec<u32> = Vec::with_capacity(digits.len() / 5 + 1);
    let mut start = 0;
    // The first chunk takes the remainder, so every later one is exactly 5 digits.
    let mut take = match digits.len() % 5 {
        0 => 5,
        r => r,
    };
    while start < digits.len() {
        let mut chunk: u64 = 0;
        for (k, &c) in digits[start..start + take].iter().enumerate() {
            // At most 5 digits, so `chunk < 58^5`. Wrapping ops because the bounds already rule
            // out overflow, and with `overflow-checks` on, checked `u64` math costs several times
            // more in wasm.
            chunk = chunk.wrapping_mul(58).wrapping_add(digit(c, offset + start + k)?);
        }
        let mul = POW58[take];
        let mut carry = chunk;
        for limb in &mut limbs {
            // limb < 2^32, mul <= 58^5 < 2^30 and carry < 2^32, so t < 2^62.
            let t = u64::from(*limb).wrapping_mul(mul).wrapping_add(carry);
            *limb = t as u32;
            carry = t >> 32;
        }
        while carry > 0 {
            limbs.push(carry as u32);
            carry >>= 32;
        }
        start += take;
        take = 5;
    }
    Ok(limbs)
}

/// Length in bytes of the number in `limbs`, whose top limb is nonzero.
fn byte_len(limbs: &[u32]) -> usize {
    limbs.last().map_or(0, |top| limbs.len() * 4 - top.leading_zeros() as usize / 8)
}

/// Encodes `input`, returning the same string as `bs58::encode(input).into_string()`.
pub(crate) fn encode(input: &[u8]) -> String {
    // Each leading zero byte is a leading '1'; the rest is one big-endian base-256 number.
    let zeros = input.iter().take_while(|&&b| b == 0).count();
    let rest = &input[zeros..];

    // The number as little-endian base-58^5 limbs. A byte carries 8/log2(58^5) ~= 0.273 limbs.
    let mut limbs: Vec<u32> = Vec::with_capacity(rest.len() * 28 / 100 + 1);
    let mut start = 0;
    let mut take = match rest.len() % 4 {
        0 => 4,
        r => r,
    };
    while start < rest.len() {
        let chunk =
            rest[start..start + take].iter().fold(0u64, |acc, &b| (acc << 8) | u64::from(b));
        let shift = 8 * take as u32;
        let mut carry = chunk;
        for limb in &mut limbs {
            // limb < 58^5 < 2^30, shift <= 32 and carry < 2^32, so t < 2^63.
            let t = (u64::from(*limb) << shift).wrapping_add(carry);
            *limb = (t % BASE58_LIMB) as u32;
            carry = t / BASE58_LIMB;
        }
        while carry > 0 {
            limbs.push((carry % BASE58_LIMB) as u32);
            carry /= BASE58_LIMB;
        }
        start += take;
        take = 4;
    }

    let mut out = String::with_capacity(zeros + limbs.len() * 5);
    out.extend(std::iter::repeat_n('1', zeros));
    if let Some((&top, low)) = limbs.split_last() {
        // The top limb is nonzero and printed without leading '1's; the others take 5 digits.
        let mut digits = [0u8; 5];
        let mut n = 0;
        let mut v = top;
        while v > 0 {
            digits[n] = ALPHABET[(v % 58) as usize];
            v /= 58;
            n += 1;
        }
        out.extend(digits[..n].iter().rev().map(|&d| char::from(d)));
        for &limb in low.iter().rev() {
            let mut v = limb;
            for slot in digits.iter_mut().rev() {
                *slot = ALPHABET[(v % 58) as usize];
                v /= 58;
            }
            out.extend(digits.iter().map(|&d| char::from(d)));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check_bytes(bytes: &[u8]) {
        let want = bs58::encode(bytes).into_string();
        assert_eq!(encode(bytes), want, "encode {bytes:?}");
        assert_eq!(decode(&want), Ok(bytes.to_vec()), "decode {want}");
    }

    fn check_str(s: &str) {
        assert_eq!(decode(s), bs58::decode(s).into_vec(), "decode {s:?}");
    }

    /// xorshift64*, so the tests need no extra dependency.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 >> 12;
            self.0 ^= self.0 << 25;
            self.0 ^= self.0 >> 27;
            self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
        }

        fn below(&mut self, n: usize) -> usize {
            (self.next() % n as u64) as usize
        }
    }

    #[test]
    fn every_input_up_to_two_bytes() {
        check_bytes(&[]);
        for a in 0..=255u8 {
            check_bytes(&[a]);
            for b in 0..=255u8 {
                check_bytes(&[a, b]);
            }
        }
    }

    #[test]
    fn every_string_up_to_two_chars() {
        // The alphabet plus the characters it leaves out, a multi-byte character and DEL.
        let chars: Vec<char> =
            ALPHABET.iter().map(|&c| char::from(c)).chain("0OIl+/ =é\u{7f}".chars()).collect();
        check_str("");
        for &a in &chars {
            check_str(&a.to_string());
            for &b in &chars {
                check_str(&format!("{a}{b}"));
            }
        }
    }

    #[test]
    fn random_bytes_match_bs58() {
        let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
        let lengths = (0..=80).chain([255, 256, 257, 1952, 1953, 3309]);
        for len in lengths {
            for _ in 0..20 {
                let mut bytes: Vec<u8> = (0..len).map(|_| rng.next() as u8).collect();
                // Leading zeros, and runs of 0x00/0xFF, exercise the carry and padding paths.
                match rng.below(4) {
                    0 => bytes.iter_mut().take(rng.below(6)).for_each(|b| *b = 0),
                    1 => bytes.iter_mut().for_each(|b| *b = 0xFF),
                    _ => {}
                }
                check_bytes(&bytes);
            }
        }
    }

    #[test]
    fn random_strings_match_bs58() {
        let mut rng = Rng(0xd1b5_4a32_d192_ed03);
        for _ in 0..5000 {
            let len = rng.below(48);
            let mut s: String =
                (0..len).map(|_| char::from(ALPHABET[rng.below(ALPHABET.len())])).collect();
            if rng.below(3) == 0 {
                s.insert_str(0, &"1".repeat(rng.below(5)));
            }
            if len > 0 && rng.below(4) == 0 {
                // One bad character somewhere: the error and its index must match bs58's.
                let bad = ['0', 'O', 'I', 'l', '_', 'é'][rng.below(6)];
                let at = s.char_indices().nth(rng.below(s.chars().count())).map_or(0, |(i, _)| i);
                s.insert(at, bad);
            }
            check_str(&s);
        }
    }

    /// `decode_bounded(s, max_len)` against `bs58`'s decode into a `max_len`-byte buffer.
    fn check_bounded_to(s: &str, max_len: usize) {
        let mut buf = vec![0u8; max_len];
        let want = bs58::decode(s).onto(&mut buf[..]).map(|n| buf[..n].to_vec());
        assert_eq!(decode_bounded(s, max_len), want, "decode_bounded {s:?} to {max_len}");
    }

    fn check_bounded(s: &str) {
        check_bounded_to(s, 32);
    }

    #[test]
    fn bounded_matches_bs58_onto() {
        let mut rng = Rng(0x2545_f491_4f6c_dd1d);
        // Up to 43 digits always fit 32 bytes and 45 never do; test around that and the zero padding.
        for _ in 0..20_000 {
            let len = rng.below(56);
            let mut s: String =
                (0..len).map(|_| char::from(ALPHABET[rng.below(ALPHABET.len())])).collect();
            if rng.below(3) == 0 {
                s.insert_str(0, &"1".repeat(rng.below(36)));
            }
            if rng.below(2) == 0 {
                // One bad character anywhere, so it lands both before and after an overflow.
                let bad = ['0', 'O', 'I', 'l', '_', 'é'][rng.below(6)];
                let at = s
                    .char_indices()
                    .nth(rng.below(s.chars().count() + 1))
                    .map_or(s.len(), |(i, _)| i);
                s.insert(at, bad);
            }
            check_bounded(&s);
        }
        for zeros in 0..=33 {
            for bytes in
                [vec![], vec![1], vec![0xFF; 32 - zeros.min(32)], vec![0xFF; 33 - zeros.min(33)]]
            {
                let mut input = vec![0u8; zeros];
                input.extend_from_slice(&bytes);
                let s = bs58::encode(&input).into_string();
                check_bounded(&s);
                check_bounded(&format!("{s}0"));
            }
        }
    }

    #[test]
    fn bounded_oversized_inputs_match_bs58() {
        // The largest and smallest numbers of each length: 44 'z's and 45 digits starting "21.."
        // are where each first outgrows 32 bytes.
        for len in [1, 2, 43, 44, 45, 46, 100, 100_000] {
            for digits in ["z".repeat(len), format!("2{}", "1".repeat(len - 1))] {
                for ones in [0, 1, 31, 32, 33, 100_000] {
                    let s = format!("{}{digits}", "1".repeat(ones));
                    check_bounded(&s);
                    for at in (0..=50).chain([len / 2, len - 1, len]).filter(|&at| at <= len) {
                        for bad in ['0', 'é'] {
                            let mut s = s.clone();
                            s.insert(ones + at, bad);
                            check_bounded(&s);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn bounded_matches_bs58_onto_for_every_size() {
        // The largest and smallest numbers of each length cross every size's limit.
        for max_len in 0..=80 {
            for len in 1..=max_len * 2 + 4 {
                for digits in ["z".repeat(len), format!("2{}", "1".repeat(len - 1))] {
                    check_bounded_to(&digits, max_len);
                    check_bounded_to(&format!("{digits}0"), max_len);
                    check_bounded_to(&format!("11{digits}"), max_len);
                }
            }
        }
        for max_len in [1952, 3309] {
            check_bounded_to(&"z".repeat(max_len * 2), max_len);
            check_bounded_to(&format!("2{}", "1".repeat(max_len * 2)), max_len);
        }
    }

    #[test]
    fn bounded_stops_early_on_huge_inputs() {
        // A full decode of these would take quadratic time; `bs58` gives up after 44 digits.
        let huge = 4 << 20;
        check_bounded(&"z".repeat(huge));
        check_bounded(&format!("{}0", "z".repeat(huge)));
        check_bounded(&"1".repeat(huge));
        check_bounded(&format!("{}0", "1".repeat(huge)));
        check_bounded(&format!("{}{}", "1".repeat(huge), "z".repeat(huge)));
    }

    #[test]
    fn known_vectors() {
        assert_eq!(encode(b"Hello World!"), "2NEpo7TZRRrLZSi2U");
        assert_eq!(encode(&[0, 0, 0x28, 0x7f, 0xb4, 0xcd]), "11233QC4");
        assert_eq!(decode("2NEpo7TZRRrLZSi2U").unwrap(), b"Hello World!");
        assert_eq!(decode("111").unwrap(), vec![0, 0, 0]);
        assert_eq!(
            decode("1a0").unwrap_err(),
            Error::InvalidCharacter { character: '0', index: 2 }
        );
        assert_eq!(decode("11é").unwrap_err(), Error::NonAsciiCharacter { index: 2 });
        // 45 digits overflow 32 bytes before the bad character is reached.
        let long = format!("{}0", "z".repeat(45));
        assert_eq!(decode_bounded(&long, 32), Err(Error::BufferTooSmall));
        assert_eq!(
            decode(&long).unwrap_err(),
            Error::InvalidCharacter { character: '0', index: 45 }
        );
    }
}
