use super::base58;
use bs58::decode::Error as B58Error;
use std::convert::TryFrom;

/// PublicKey curve
#[derive(Debug, Clone, Copy, PartialOrd, Ord, Eq, PartialEq)]
#[cfg_attr(
    feature = "borsh",
    derive(borsh::BorshSerialize, borsh::BorshDeserialize),
    borsh(use_discriminant = true)
)]
#[cfg_attr(feature = "abi", derive(borsh::BorshSchema))]
#[repr(u8)]
pub enum CurveType {
    ED25519 = 0,
    SECP256K1 = 1,
    /// FIPS 204 ML-DSA-65 post-quantum signature scheme.
    ///
    /// Added in nearcore 2.13 (protocol v85) as a third access-key/signature
    /// scheme alongside ed25519 and secp256k1. Only the full public-key form is
    /// represented here (1952 raw bytes); the SHA3-256 hash the trie stores
    /// (`ml-dsa-65-hash:`) is a [`PublicKeyHandle`].
    MLDSA65 = 2,
}

impl CurveType {
    fn from_u8(val: u8) -> Result<Self, ParsePublicKeyError> {
        match val {
            0 => Ok(CurveType::ED25519),
            1 => Ok(CurveType::SECP256K1),
            2 => Ok(CurveType::MLDSA65),
            _ => Err(ParsePublicKeyError { kind: ParsePublicKeyErrorKind::UnknownCurve }),
        }
    }

    /// Get the length of bytes associated to this CurveType
    const fn data_len(&self) -> usize {
        match self {
            CurveType::ED25519 => 32,
            CurveType::SECP256K1 => 64,
            CurveType::MLDSA65 => 1952,
        }
    }
}

impl std::fmt::Display for CurveType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CurveType::ED25519 => write!(f, "ed25519"),
            CurveType::SECP256K1 => write!(f, "secp256k1"),
            CurveType::MLDSA65 => write!(f, "ml-dsa-65"),
        }
    }
}

impl std::str::FromStr for CurveType {
    type Err = ParsePublicKeyError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if value.eq_ignore_ascii_case("ed25519") {
            Ok(CurveType::ED25519)
        } else if value.eq_ignore_ascii_case("secp256k1") {
            Ok(CurveType::SECP256K1)
        } else if value.eq_ignore_ascii_case("ml-dsa-65") {
            Ok(CurveType::MLDSA65)
        } else {
            Err(ParsePublicKeyError { kind: ParsePublicKeyErrorKind::UnknownCurve })
        }
    }
}

#[cfg(all(not(target_arch = "wasm32"), feature = "near-crypto-interop"))]
const _: () = {
    impl TryFrom<PublicKey> for near_crypto::PublicKey {
        type Error = ParsePublicKeyError;

        fn try_from(public_key: PublicKey) -> Result<Self, Self::Error> {
            let curve_type = CurveType::from_u8(public_key.data[0])?;
            let expected_len = curve_type.data_len();

            let key_bytes = public_key.into_bytes();
            if key_bytes.len() != expected_len + 1 {
                return Err(ParsePublicKeyError {
                    kind: ParsePublicKeyErrorKind::InvalidLength(key_bytes.len()),
                });
            }

            let data = &key_bytes.as_slice()[1..];
            match curve_type {
                CurveType::ED25519 => {
                    let public_key = near_crypto::PublicKey::ED25519(
                        near_crypto::ED25519PublicKey::try_from(data).unwrap(),
                    );
                    Ok(public_key)
                }
                CurveType::SECP256K1 => {
                    let public_key = near_crypto::PublicKey::SECP256K1(
                        near_crypto::Secp256K1PublicKey::try_from(data).unwrap(),
                    );
                    Ok(public_key)
                }
                CurveType::MLDSA65 => {
                    let public_key = near_crypto::PublicKey::MLDSA65(
                        near_crypto::MlDsa65PublicKey::try_from(data).unwrap(),
                    );
                    Ok(public_key)
                }
            }
        }
    }

    impl From<near_crypto::PublicKey> for PublicKey {
        fn from(value: near_crypto::PublicKey) -> Self {
            let curve_type = match value {
                near_crypto::PublicKey::ED25519(_) => CurveType::ED25519,
                near_crypto::PublicKey::SECP256K1(_) => CurveType::SECP256K1,
                near_crypto::PublicKey::MLDSA65(_) => CurveType::MLDSA65,
            };
            Self { data: [[curve_type as u8].as_slice(), value.key_data()].concat() }
        }
    }
};

/// Public key in a binary format with base58 string serialization with human-readable curve.
/// The key types currently supported are `ed25519`, `secp256k1`, and `ml-dsa-65`.
///
/// Ed25519 public keys accepted are 32 bytes, secp256k1 keys are the uncompressed 64 format,
/// and ml-dsa-65 (FIPS 204 ML-DSA-65, added in nearcore 2.13) keys are 1952 bytes.
///
/// # Example
/// ```
/// use near_sdk_core::types::PublicKey;
///
/// // Compressed ed25519 key
/// let ed: PublicKey = "ed25519:6E8sCci9badyRkXb3JoRpBj5p8C6Tw41ELDZoiihKEtp".parse()
///             .unwrap();
///
/// // Uncompressed secp256k1 key
/// let secp256k1: PublicKey = "secp256k1:5r22SrjrDvgY3wdQsnjgxkeAbU1VcM71FYvALEQWihjM3Xk4Be1CpETTqFccChQr4iJwDroSDVmgaWZv2AcXvYeL"
///             .parse()
///             .unwrap();
/// ```
#[derive(Debug, Clone, PartialEq, PartialOrd, Ord, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde_with::SerializeDisplay, serde_with::DeserializeFromStr))]
#[cfg_attr(feature = "abi", derive(borsh::BorshSchema))]
pub struct PublicKey {
    data: Vec<u8>,
}

impl PublicKey {
    fn split_key_type_data(value: &str) -> Result<(CurveType, &str), ParsePublicKeyError> {
        if let Some(idx) = value.find(':') {
            let (prefix, key_data) = value.split_at(idx);
            Ok((prefix.parse::<CurveType>()?, &key_data[1..]))
        } else {
            // If there is no Default is ED25519.
            Ok((CurveType::ED25519, value))
        }
    }

    pub fn from_parts(curve: CurveType, data: Vec<u8>) -> Result<Self, ParsePublicKeyError> {
        let expected_length = curve.data_len();
        if data.len() != expected_length {
            return Err(ParsePublicKeyError {
                kind: ParsePublicKeyErrorKind::InvalidLength(data.len()),
            });
        }
        let mut bytes = Vec::with_capacity(1 + expected_length);
        bytes.push(curve as u8);
        bytes.extend(data);

        Ok(Self { data: bytes })
    }

    /// Returns a byte slice of this `PublicKey`'s contents.
    pub fn as_bytes(&self) -> &[u8] {
        &self.data
    }

    /// Converts a `PublicKey` into a byte vector.
    pub fn into_bytes(self) -> Vec<u8> {
        self.data
    }

    /// Get info about the CurveType for this public key
    pub fn curve_type(&self) -> CurveType {
        CurveType::from_u8(self.data[0]).unwrap_or_else(|_| abort!())
    }
}

impl From<PublicKey> for Vec<u8> {
    fn from(v: PublicKey) -> Vec<u8> {
        v.data
    }
}

impl TryFrom<Vec<u8>> for PublicKey {
    type Error = ParsePublicKeyError;

    fn try_from(data: Vec<u8>) -> Result<Self, Self::Error> {
        if data.is_empty() {
            return Err(ParsePublicKeyError {
                kind: ParsePublicKeyErrorKind::InvalidLength(data.len()),
            });
        }

        let curve = CurveType::from_u8(data[0])?;
        if data.len() != curve.data_len() + 1 {
            return Err(ParsePublicKeyError {
                kind: ParsePublicKeyErrorKind::InvalidLength(data.len()),
            });
        }
        Ok(Self { data })
    }
}

#[cfg(feature = "borsh")]
impl borsh::BorshSerialize for PublicKey {
    fn serialize<W: std::io::Write>(&self, writer: &mut W) -> std::io::Result<()> {
        borsh::BorshSerialize::serialize(&self.data, writer)
    }
}

#[cfg(feature = "borsh")]
impl borsh::BorshDeserialize for PublicKey {
    fn deserialize_reader<R: std::io::Read>(reader: &mut R) -> std::io::Result<Self> {
        <Vec<u8> as borsh::BorshDeserialize>::deserialize_reader(reader).and_then(|s| {
            Self::try_from(s).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
        })
    }
}

#[cfg(feature = "schemars-v0_8")]
impl schemars_v0_8::JsonSchema for PublicKey {
    fn is_referenceable() -> bool {
        false
    }

    fn schema_name() -> String {
        String::schema_name()
    }

    fn json_schema(
        r#gen: &mut schemars_v0_8::r#gen::SchemaGenerator,
    ) -> schemars_v0_8::schema::Schema {
        String::json_schema(r#gen)
    }
}

impl std::fmt::Display for PublicKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.curve_type() {
            CurveType::ED25519 => {
                write!(f, "ed25519:{}", base58::encode(&self.data[1..]))
            }
            CurveType::SECP256K1 => {
                write!(f, "secp256k1:{}", base58::encode(&self.data[1..]))
            }
            CurveType::MLDSA65 => {
                write!(f, "ml-dsa-65:{}", base58::encode(&self.data[1..]))
            }
        }
    }
}

impl From<&PublicKey> for String {
    fn from(public_key: &PublicKey) -> Self {
        public_key.to_string()
    }
}

impl std::str::FromStr for PublicKey {
    type Err = ParsePublicKeyError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let (curve, key_data) = PublicKey::split_key_type_data(value)?;
        // Bounded, so an oversized string fails fast instead of being decoded in full.
        let data = base58::decode_bounded(key_data, curve.data_len())?;
        Self::from_parts(curve, data)
    }
}
#[derive(Debug)]
pub struct ParsePublicKeyError {
    kind: ParsePublicKeyErrorKind,
}

#[derive(Debug)]
enum ParsePublicKeyErrorKind {
    InvalidLength(usize),
    Base58(B58Error),
    UnknownCurve,
    InvalidData(&'static str),
}

impl std::fmt::Display for ParsePublicKeyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.kind {
            ParsePublicKeyErrorKind::InvalidLength(l) => {
                write!(
                    f,
                    "invalid length of the public key: got {l} bytes \
                     (expected 32 for ed25519, 64 for secp256k1, 1952 for ml-dsa-65)"
                )
            }
            ParsePublicKeyErrorKind::Base58(e) => write!(f, "base58 decoding error: {e}"),
            ParsePublicKeyErrorKind::UnknownCurve => write!(f, "unknown curve kind"),
            ParsePublicKeyErrorKind::InvalidData(message) => f.write_str(message),
        }
    }
}

impl From<B58Error> for ParsePublicKeyError {
    fn from(e: B58Error) -> Self {
        Self { kind: ParsePublicKeyErrorKind::Base58(e) }
    }
}

impl std::error::Error for ParsePublicKeyError {}

/// Decodes base58 `data` that must be exactly `N` bytes long. Input that can't fit `N` bytes is
/// rejected without decoding it in full.
fn decode_base58<const N: usize>(data: &str) -> Result<[u8; N], ParsePublicKeyError> {
    let data = base58::decode_bounded(data, N)?;
    data.try_into().map_err(|data: Vec<u8>| ParsePublicKeyError {
        kind: ParsePublicKeyErrorKind::InvalidLength(data.len()),
    })
}

/// Domain-separation tag nearcore prepends to a full ML-DSA-65 public key before hashing it
/// into its on-trie handle.
const ML_DSA_65_PUBKEY_HASH_DOMAIN: &[u8] = b"near:ml-dsa-65-pubkey-hash:v1";

/// Length of a full ML-DSA-65 public key.
const ML_DSA_65_PUBLIC_KEY_LENGTH: usize = 1952;

const ML_DSA_65_HASH_PREFIX: &str = "ml-dsa-65-hash:";

/// SHA3-256, through the host function on-chain and pure Rust everywhere else.
fn sha3_256(input: &[u8]) -> [u8; 32] {
    #[cfg(any(near, feature = "__near-sdk-unit-testing"))]
    {
        near_sdk_env::sha3_256(input)
    }
    #[cfg(not(any(near, feature = "__near-sdk-unit-testing")))]
    {
        use sha3::Digest;
        sha3::Sha3_256::digest(input).into()
    }
}

/// Compact on-trie form of an access key.
///
/// This mirrors nearcore's `PublicKeyHandle`: the full key for `ed25519` and `secp256k1`, and the
/// 32-byte SHA3-256 hash (with a domain-separation prefix) for ML-DSA-65, whose full 1952-byte key
/// is never stored on-chain. Build one from a [`PublicKey`] with [`From`] / [`Into`]; the ML-DSA-65
/// hashing is done for you.
///
/// The borsh encoding is a single tag byte (`0` ed25519, `1` secp256k1, `3` ML-DSA-65 hash) followed
/// by the raw bytes, and the ordering is by tag, then by bytes, so a `BTreeSet<PublicKeyHandle>`
/// serializes exactly like nearcore's.
///
/// # Example
/// ```
/// # use near_sdk as _;
/// use near_sdk_core::types::{PublicKey, PublicKeyHandle};
///
/// let pk: PublicKey = "ed25519:6E8sCci9badyRkXb3JoRpBj5p8C6Tw41ELDZoiihKEtp".parse().unwrap();
/// let handle = PublicKeyHandle::from(&pk);
/// assert_eq!(handle.to_string(), "ed25519:6E8sCci9badyRkXb3JoRpBj5p8C6Tw41ELDZoiihKEtp");
/// assert_eq!(handle.to_string().parse::<PublicKeyHandle>().unwrap(), handle);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde_with::SerializeDisplay, serde_with::DeserializeFromStr))]
#[cfg_attr(
    feature = "borsh",
    derive(borsh::BorshSerialize, borsh::BorshDeserialize),
    borsh(use_discriminant = true)
)]
#[cfg_attr(feature = "abi", derive(borsh::BorshSchema))]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
#[repr(u8)]
pub enum PublicKeyHandle {
    /// Full ed25519 public key.
    ED25519([u8; 32]) = 0,
    /// Full secp256k1 public key (uncompressed, 64 bytes).
    SECP256K1([u8; 64]) = 1,
    /// SHA3-256 hash of an ML-DSA-65 public key. This is what the trie stores; the full key is
    /// carried separately in transactions.
    MLDSA65Hash([u8; 32]) = 3,
}

impl PublicKeyHandle {
    /// Derives the on-trie handle of a raw 1952-byte ML-DSA-65 public key, exactly as nearcore
    /// does: `SHA3-256("near:ml-dsa-65-pubkey-hash:v1" || key)`.
    pub fn from_ml_dsa_65_public_key(public_key: &[u8; ML_DSA_65_PUBLIC_KEY_LENGTH]) -> Self {
        let mut input = Vec::with_capacity(ML_DSA_65_PUBKEY_HASH_DOMAIN.len() + public_key.len());
        input.extend_from_slice(ML_DSA_65_PUBKEY_HASH_DOMAIN);
        input.extend_from_slice(public_key);
        Self::MLDSA65Hash(sha3_256(&input))
    }

    /// The raw bytes of the handle, without the tag byte.
    pub fn key_data(&self) -> &[u8] {
        match self {
            Self::ED25519(data) => data,
            Self::SECP256K1(data) => data,
            Self::MLDSA65Hash(data) => data,
        }
    }
}

impl From<&PublicKey> for PublicKeyHandle {
    fn from(public_key: &PublicKey) -> Self {
        let data = &public_key.as_bytes()[1..];
        match public_key.curve_type() {
            CurveType::ED25519 => Self::ED25519(data.try_into().unwrap_or_else(|_| abort!())),
            CurveType::SECP256K1 => Self::SECP256K1(data.try_into().unwrap_or_else(|_| abort!())),
            CurveType::MLDSA65 => {
                Self::from_ml_dsa_65_public_key(data.try_into().unwrap_or_else(|_| abort!()))
            }
        }
    }
}

impl From<PublicKey> for PublicKeyHandle {
    fn from(public_key: PublicKey) -> Self {
        Self::from(&public_key)
    }
}

#[cfg(all(not(target_arch = "wasm32"), feature = "near-crypto-interop"))]
const _: () = {
    impl From<near_crypto::PublicKeyHandle> for PublicKeyHandle {
        fn from(handle: near_crypto::PublicKeyHandle) -> Self {
            match handle {
                near_crypto::PublicKeyHandle::ED25519(key) => Self::ED25519(key.0),
                near_crypto::PublicKeyHandle::SECP256K1(key) => {
                    // SAFETY: a secp256k1 public key is always 64 bytes
                    Self::SECP256K1(key.as_ref().try_into().unwrap())
                }
                near_crypto::PublicKeyHandle::MlDsa65(hash) => Self::MLDSA65Hash(hash.0),
            }
        }
    }

    impl From<PublicKeyHandle> for near_crypto::PublicKeyHandle {
        fn from(handle: PublicKeyHandle) -> Self {
            match handle {
                PublicKeyHandle::ED25519(data) => {
                    Self::ED25519(near_crypto::ED25519PublicKey(data))
                }
                PublicKeyHandle::SECP256K1(data) => {
                    Self::SECP256K1(near_crypto::Secp256K1PublicKey::from(data))
                }
                PublicKeyHandle::MLDSA65Hash(hash) => {
                    Self::MlDsa65(near_crypto::MlDsa65PublicKeyHandle(hash))
                }
            }
        }
    }

    impl From<&near_crypto::PublicKey> for PublicKeyHandle {
        fn from(public_key: &near_crypto::PublicKey) -> Self {
            near_crypto::PublicKeyHandle::from(public_key).into()
        }
    }

    impl From<near_crypto::PublicKey> for PublicKeyHandle {
        fn from(public_key: near_crypto::PublicKey) -> Self {
            Self::from(&public_key)
        }
    }
};

impl std::fmt::Display for PublicKeyHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let prefix = match self {
            Self::ED25519(_) => "ed25519:",
            Self::SECP256K1(_) => "secp256k1:",
            Self::MLDSA65Hash(_) => ML_DSA_65_HASH_PREFIX,
        };
        write!(f, "{prefix}{}", base58::encode(self.key_data()))
    }
}

impl std::str::FromStr for PublicKeyHandle {
    type Err = ParsePublicKeyError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if let Some(data) = value.strip_prefix(ML_DSA_65_HASH_PREFIX) {
            return decode_base58(data).map(Self::MLDSA65Hash);
        }
        let (curve, data) = PublicKey::split_key_type_data(value)?;
        match curve {
            CurveType::ED25519 => decode_base58(data).map(Self::ED25519),
            CurveType::SECP256K1 => decode_base58(data).map(Self::SECP256K1),
            CurveType::MLDSA65 => Err(ParsePublicKeyError {
                kind: ParsePublicKeyErrorKind::InvalidData(
                    "a full ml-dsa-65 public key is not a handle; convert it with \
                     `PublicKeyHandle::from(PublicKey)` or use the `ml-dsa-65-hash:` form",
                ),
            }),
        }
    }
}

#[cfg(feature = "schemars-v0_8")]
impl schemars_v0_8::JsonSchema for PublicKeyHandle {
    fn is_referenceable() -> bool {
        false
    }

    fn schema_name() -> String {
        String::schema_name()
    }

    fn json_schema(
        r#gen: &mut schemars_v0_8::r#gen::SchemaGenerator,
    ) -> schemars_v0_8::schema::Schema {
        String::json_schema(r#gen)
    }
}

/// A plain string, inlined, like the `schemars-v0_8` impl.
#[cfg(feature = "schemars-v1")]
impl schemars_v1::JsonSchema for PublicKeyHandle {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        String::schema_name()
    }

    fn json_schema(generator: &mut schemars_v1::SchemaGenerator) -> schemars_v1::Schema {
        String::json_schema(generator)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "borsh")]
    use crate::borsh::{BorshDeserialize, BorshSerialize};
    use std::convert::TryInto;
    use std::str::FromStr;

    fn expected_key() -> PublicKey {
        let mut key = vec![CurveType::ED25519 as u8];
        key.extend(
            bs58::decode("6E8sCci9badyRkXb3JoRpBj5p8C6Tw41ELDZoiihKEtp").into_vec().unwrap(),
        );
        key.try_into().unwrap()
    }

    #[cfg(feature = "serde")]
    #[test]
    fn test_public_key_deser() {
        let key: PublicKey =
            serde_json::from_str("\"ed25519:6E8sCci9badyRkXb3JoRpBj5p8C6Tw41ELDZoiihKEtp\"")
                .unwrap();
        assert_eq!(key, expected_key());
    }

    #[cfg(feature = "serde")]
    #[test]
    fn test_public_key_ser() {
        let key: PublicKey = expected_key();
        let actual: String = serde_json::to_string(&key).unwrap();
        assert_eq!(actual, "\"ed25519:6E8sCci9badyRkXb3JoRpBj5p8C6Tw41ELDZoiihKEtp\"");
    }

    #[test]
    fn test_public_key_from_str() {
        let key =
            PublicKey::from_str("ed25519:6E8sCci9badyRkXb3JoRpBj5p8C6Tw41ELDZoiihKEtp").unwrap();
        assert_eq!(key, expected_key());
    }

    #[test]
    fn test_public_key_to_string() {
        let key: PublicKey = expected_key();
        let actual: String = String::from(&key);
        assert_eq!(actual, "ed25519:6E8sCci9badyRkXb3JoRpBj5p8C6Tw41ELDZoiihKEtp");
    }

    #[test]
    fn test_public_key_display() {
        let key: PublicKey = expected_key();
        // Display and From<&PublicKey> for String should produce the same output
        let display_output = format!("{}", key);
        let from_output = String::from(&key);
        assert_eq!(display_output, from_output);
        assert_eq!(display_output, "ed25519:6E8sCci9badyRkXb3JoRpBj5p8C6Tw41ELDZoiihKEtp");
    }

    #[test]
    fn test_public_key_display_secp256k1() {
        let key: PublicKey = "secp256k1:5r22SrjrDvgY3wdQsnjgxkeAbU1VcM71FYvALEQWihjM3Xk4Be1CpETTqFccChQr4iJwDroSDVmgaWZv2AcXvYeL".parse().unwrap();
        let display_output = format!("{}", key);
        assert!(display_output.starts_with("secp256k1:"));
    }

    #[test]
    fn test_curve_type_display() {
        assert_eq!(CurveType::ED25519.to_string(), "ed25519");
        assert_eq!(CurveType::SECP256K1.to_string(), "secp256k1");
        assert_eq!(CurveType::MLDSA65.to_string(), "ml-dsa-65");
    }

    #[test]
    fn test_curve_type_display_roundtrip() {
        // Display -> FromStr should roundtrip
        let ed = CurveType::ED25519;
        let parsed: CurveType = ed.to_string().parse().unwrap();
        assert_eq!(ed, parsed);

        let secp = CurveType::SECP256K1;
        let parsed: CurveType = secp.to_string().parse().unwrap();
        assert_eq!(secp, parsed);

        let mldsa = CurveType::MLDSA65;
        let parsed: CurveType = mldsa.to_string().parse().unwrap();
        assert_eq!(mldsa, parsed);
    }

    #[test]
    fn test_curve_type_from_u8_mldsa65() {
        // Borsh tag / discriminant for ML-DSA-65 must be 2 (matches nearcore).
        assert_eq!(CurveType::MLDSA65 as u8, 2);
        let parsed = CurveType::from_u8(2).unwrap();
        assert_eq!(parsed, CurveType::MLDSA65);
    }

    #[test]
    fn test_parse_public_key_error_invalid_length_message() {
        // Ensure the error message mentions all expected lengths
        let err = ParsePublicKeyError { kind: ParsePublicKeyErrorKind::InvalidLength(48) };
        let msg = err.to_string();
        assert!(msg.contains("48"), "should show actual length");
        assert!(msg.contains("32"), "should mention ed25519 expected length");
        assert!(msg.contains("64"), "should mention secp256k1 expected length");
        assert!(msg.contains("1952"), "should mention ml-dsa-65 expected length");
    }

    #[test]
    fn test_parse_public_key_error_unknown_curve() {
        let err = ParsePublicKeyError { kind: ParsePublicKeyErrorKind::UnknownCurve };
        assert_eq!(err.to_string(), "unknown curve kind");
    }

    #[test]
    fn test_parse_public_key_error_implements_std_error() {
        let err = ParsePublicKeyError { kind: ParsePublicKeyErrorKind::UnknownCurve };
        let _: &dyn std::error::Error = &err;
    }

    #[cfg(feature = "borsh")]
    #[test]
    fn test_public_key_borsh_format_change() {
        // Original struct to reference Borsh serialization from
        #[derive(BorshSerialize, BorshDeserialize)]
        struct PublicKeyRef(Vec<u8>);

        let mut data = vec![CurveType::ED25519 as u8];
        data.extend(
            bs58::decode("6E8sCci9badyRkXb3JoRpBj5p8C6Tw41ELDZoiihKEtp").into_vec().unwrap(),
        );

        // Test internal serialization of Vec<u8> is the same:
        let old_key = PublicKeyRef(data.clone());
        let old_encoded_key = borsh::to_vec(&old_key).unwrap();
        let new_key: PublicKey = data.try_into().unwrap();
        let new_encoded_key = borsh::to_vec(&new_key).unwrap();
        assert_eq!(old_encoded_key, new_encoded_key);
        assert_eq!(
            &new_encoded_key,
            &bs58::decode("279Zpep9MBBg4nKsVmTQE7NbXZkWdxti6HS1yzhp8qnc1ExS7gU")
                .into_vec()
                .unwrap()
        );

        let decoded_key = PublicKey::try_from_slice(&new_encoded_key).unwrap();
        assert_eq!(decoded_key, new_key);
    }

    #[test]
    fn test_public_key_mldsa65_string_roundtrip() {
        // ML-DSA-65 full public keys are 1952 raw bytes.
        let data = vec![1u8; CurveType::MLDSA65.data_len()];
        let key = PublicKey::from_parts(CurveType::MLDSA65, data).unwrap();

        let encoded = key.to_string();
        assert!(encoded.starts_with("ml-dsa-65:"), "expected `ml-dsa-65:` prefix, got {encoded}");

        let parsed = PublicKey::from_str(&encoded).unwrap();
        assert_eq!(parsed, key);
        assert_eq!(parsed.curve_type(), CurveType::MLDSA65);
    }

    #[cfg(feature = "borsh")]
    #[test]
    fn test_public_key_mldsa65_borsh_roundtrip() {
        // Proves `signer_account_pk`-style decoding of a 1953-byte (tag + key)
        // borsh blob works for ML-DSA-65.
        let data = vec![7u8; CurveType::MLDSA65.data_len()];
        let key = PublicKey::from_parts(CurveType::MLDSA65, data).unwrap();

        let encoded = borsh::to_vec(&key).unwrap();
        let decoded = PublicKey::try_from_slice(&encoded).unwrap();
        assert_eq!(decoded, key);
        assert_eq!(decoded.curve_type(), CurveType::MLDSA65);
    }

    #[test]
    fn test_public_key_mldsa65_invalid_length() {
        // A key with the ml-dsa-65 prefix but the wrong number of bytes must error.
        let err = PublicKey::from_parts(CurveType::MLDSA65, vec![1u8; 100]).unwrap_err();
        assert!(matches!(err.kind, ParsePublicKeyErrorKind::InvalidLength(100)));
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "near-crypto-interop"))]
    #[test]
    fn test_public_key_mldsa65_near_crypto_roundtrip() {
        // A valid 1952-byte ML-DSA-65 public key must survive a full
        // SDK <-> near_crypto round-trip in both directions. Built from raw
        // bytes so the test does not depend on near-crypto's `rand` feature.
        let raw = vec![7u8; CurveType::MLDSA65.data_len()];
        let sdk_pk = PublicKey::from_parts(CurveType::MLDSA65, raw.clone()).unwrap();

        // SDK -> near_crypto
        let near_pk: near_crypto::PublicKey = sdk_pk.clone().try_into().unwrap();
        assert!(matches!(near_pk, near_crypto::PublicKey::MLDSA65(_)));
        assert_eq!(near_pk.key_data(), raw.as_slice());

        // near_crypto -> SDK, recovering the original key.
        let back: PublicKey = near_pk.into();
        assert_eq!(back, sdk_pk);
        assert_eq!(back.curve_type(), CurveType::MLDSA65);
    }

    #[test]
    #[cfg(all(feature = "borsh", feature = "serde"))]
    fn public_key_handle_from_public_key() {
        let ed: PublicKey = "ed25519:6E8sCci9badyRkXb3JoRpBj5p8C6Tw41ELDZoiihKEtp".parse().unwrap();
        let handle = PublicKeyHandle::from(&ed);
        assert_eq!(handle.key_data(), &ed.as_bytes()[1..]);
        assert_eq!(borsh::to_vec(&handle).unwrap(), ed.as_bytes());
        assert_eq!(handle.to_string(), ed.to_string());

        let secp: PublicKey = "secp256k1:5r22SrjrDvgY3wdQsnjgxkeAbU1VcM71FYvALEQWihjM3Xk4Be1CpETTqFccChQr4iJwDroSDVmgaWZv2AcXvYeL".parse().unwrap();
        let handle = PublicKeyHandle::from(&secp);
        assert_eq!(borsh::to_vec(&handle).unwrap(), secp.as_bytes());
        assert_eq!(handle.to_string(), secp.to_string());

        // ML-DSA-65: the handle is the domain-separated SHA3-256 of the raw key, tag 3.
        let raw = [0x42u8; ML_DSA_65_PUBLIC_KEY_LENGTH];
        let ml_dsa = PublicKey::from_parts(CurveType::MLDSA65, raw.to_vec()).unwrap();
        let handle = PublicKeyHandle::from(&ml_dsa);
        let expected = sha3_256(&[ML_DSA_65_PUBKEY_HASH_DOMAIN, &raw[..]].concat());
        assert_eq!(handle, PublicKeyHandle::MLDSA65Hash(expected));
        let encoded = borsh::to_vec(&handle).unwrap();
        assert_eq!(encoded[0], 3);
        assert_eq!(&encoded[1..], &expected);
        assert_eq!(
            handle.to_string(),
            format!("ml-dsa-65-hash:{}", bs58::encode(expected).into_string())
        );
    }

    #[test]
    #[cfg(feature = "serde")]
    fn public_key_handle_parse_roundtrip() {
        for handle in [
            PublicKeyHandle::ED25519([7; 32]),
            PublicKeyHandle::SECP256K1([8; 64]),
            PublicKeyHandle::MLDSA65Hash([9; 32]),
        ] {
            assert_eq!(handle.to_string().parse::<PublicKeyHandle>().unwrap(), handle);
            let json = serde_json::to_string(&handle).unwrap();
            assert_eq!(json, format!("\"{handle}\""));
            assert_eq!(serde_json::from_str::<PublicKeyHandle>(&json).unwrap(), handle);
        }
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "near-crypto-interop"))]
    #[test]
    fn public_key_handle_near_crypto_roundtrip() {
        let ml_dsa = PublicKey::from_parts(CurveType::MLDSA65, vec![0x5A; 1952]).unwrap();
        let keys: [PublicKey; 3] = [
            "ed25519:6E8sCci9badyRkXb3JoRpBj5p8C6Tw41ELDZoiihKEtp".parse().unwrap(),
            "secp256k1:5r22SrjrDvgY3wdQsnjgxkeAbU1VcM71FYvALEQWihjM3Xk4Be1CpETTqFccChQr4iJwDroSDVmgaWZv2AcXvYeL".parse().unwrap(),
            ml_dsa,
        ];
        for key in keys {
            let handle = PublicKeyHandle::from(&key);
            let near_key: near_crypto::PublicKey = key.try_into().unwrap();

            // Our ML-DSA-65 hashing agrees with near-crypto's, and so does the string form.
            assert_eq!(PublicKeyHandle::from(&near_key), handle);
            assert_eq!(PublicKeyHandle::from(near_key.clone()), handle);
            let near_handle = near_crypto::PublicKeyHandle::from(handle.clone());
            assert_eq!(near_handle, near_crypto::PublicKeyHandle::from(near_key));
            assert_eq!(near_handle.to_string(), handle.to_string());
            assert_eq!(PublicKeyHandle::from(near_handle), handle);
        }
    }

    #[test]
    fn public_key_handle_parse_errors() {
        let kind = |value: &str| value.parse::<PublicKeyHandle>().unwrap_err().kind;

        // A full ML-DSA-65 key is a `PublicKey`, never a handle.
        assert!(matches!(kind("ml-dsa-65:abc"), ParsePublicKeyErrorKind::InvalidData(_)));
        assert!(matches!(kind("rsa:abc"), ParsePublicKeyErrorKind::UnknownCurve));
        assert!(matches!(kind("ed25519:0OIl"), ParsePublicKeyErrorKind::Base58(_)));

        let short = bs58::encode([9u8; 31]).into_string();
        let long = bs58::encode([9u8; 33]).into_string();
        assert!(matches!(
            kind(&format!("ml-dsa-65-hash:{short}")),
            ParsePublicKeyErrorKind::InvalidLength(31)
        ));
        // Too long to fit the key: rejected before a full decode, like `Base58CryptoHash`.
        assert!(matches!(
            kind(&format!("ed25519:{long}")),
            ParsePublicKeyErrorKind::Base58(B58Error::BufferTooSmall)
        ));
        // No prefix defaults to ed25519, like `PublicKey`.
        assert_eq!(
            bs58::encode([7u8; 32]).into_string().parse::<PublicKeyHandle>().unwrap(),
            PublicKeyHandle::ED25519([7; 32])
        );
    }

    #[test]
    fn oversized_base58_is_rejected_before_decoding() {
        // Decoding is quadratic in the length: a full decode of these takes seconds.
        let digits = "z".repeat(1_000_000);
        let too_long = |kind: ParsePublicKeyErrorKind| {
            matches!(kind, ParsePublicKeyErrorKind::Base58(B58Error::BufferTooSmall))
        };
        for prefix in ["", "ed25519:", "secp256k1:", "ml-dsa-65:"] {
            let err = format!("{prefix}{digits}").parse::<PublicKey>().unwrap_err();
            assert!(too_long(err.kind), "PublicKey {prefix}");
        }
        for prefix in ["", "ed25519:", "secp256k1:", "ml-dsa-65-hash:"] {
            let err = format!("{prefix}{digits}").parse::<PublicKeyHandle>().unwrap_err();
            assert!(too_long(err.kind), "PublicKeyHandle {prefix}");
        }
    }

    #[test]
    fn longest_and_shortest_encodings_still_parse() {
        // All 0xFF bytes is the longest encoding of each size, all zeros the shortest.
        for curve in [CurveType::ED25519, CurveType::SECP256K1, CurveType::MLDSA65] {
            for byte in [0x00, 0xFF] {
                let key = PublicKey::from_parts(curve, vec![byte; curve.data_len()]).unwrap();
                assert_eq!(key.to_string().parse::<PublicKey>().unwrap(), key);
            }
            // One byte too many no longer fits.
            let long =
                format!("{curve}:{}", bs58::encode(vec![0xFF; curve.data_len() + 1]).into_string());
            assert!(matches!(
                long.parse::<PublicKey>().unwrap_err().kind,
                ParsePublicKeyErrorKind::Base58(B58Error::BufferTooSmall)
            ));
        }
        for handle in [
            PublicKeyHandle::ED25519([0xFF; 32]),
            PublicKeyHandle::SECP256K1([0xFF; 64]),
            PublicKeyHandle::MLDSA65Hash([0xFF; 32]),
            PublicKeyHandle::ED25519([0; 32]),
            PublicKeyHandle::SECP256K1([0; 64]),
            PublicKeyHandle::MLDSA65Hash([0; 32]),
        ] {
            assert_eq!(handle.to_string().parse::<PublicKeyHandle>().unwrap(), handle);
        }
    }

    #[test]
    #[cfg(feature = "schemars-v1")]
    fn public_key_handle_schemars_v1() {
        use schemars_v1::json_schema;

        // 1.x names `String` "string" (0.8: "String"); the handle reuses its schema either way.
        assert_eq!(
            schemars_v1::schema_for!(PublicKeyHandle),
            json_schema!({
                "$schema": "https://json-schema.org/draft/2020-12/schema",
                "title": "string",
                "type": "string",
            })
        );
        // Inlined into containing schemas rather than added to `$defs`, as with 0.8.
        let mut generator = schemars_v1::SchemaGenerator::default();
        assert_eq!(generator.subschema_for::<PublicKeyHandle>(), json_schema!({"type": "string"}));
        assert!(generator.definitions().is_empty());
    }
}
