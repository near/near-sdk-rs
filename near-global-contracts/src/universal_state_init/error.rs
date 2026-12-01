/// Why bytes are not a valid [`RawStateInit`] payload.
///
/// Mirrors nearcore's `near_primitives_core::universal_state_init::StateInitError`. The host
/// function `universal_state_init_to_account_id` reports these as exit statuses `1` and `2`, and
/// [`RawStateInit::validate_canonical`] returns them for the versions this crate knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StateInitError {
    /// The bytes do not decode into a `UniversalStateInit`: malformed, truncated, trailing
    /// bytes, or a version the decoder does not know.
    Malformed,
    /// The bytes decode, but are not the canonical borsh encoding of the result (unsorted or
    /// duplicate storage keys or access-key handles).
    NonCanonical,
}

impl core::fmt::Display for StateInitError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::Malformed => "bytes do not decode into a universal state init",
            Self::NonCanonical => "state init is not in canonical borsh form",
        })
    }
}

impl std::error::Error for StateInitError {}

#[cfg(feature = "near-primitives-interop")]
const _: () = {
    use near_primitives_core::universal_state_init::StateInitError as NearcoreStateInitError;

    impl From<NearcoreStateInitError> for StateInitError {
        #[inline]
        fn from(error: NearcoreStateInitError) -> Self {
            match error {
                NearcoreStateInitError::Malformed => Self::Malformed,
                NearcoreStateInitError::NonCanonical => Self::NonCanonical,
            }
        }
    }

    impl From<StateInitError> for NearcoreStateInitError {
        #[inline]
        fn from(error: StateInitError) -> Self {
            match error {
                StateInitError::Malformed => Self::Malformed,
                StateInitError::NonCanonical => Self::NonCanonical,
            }
        }
    }
};
