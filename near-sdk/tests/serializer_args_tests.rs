use near_sdk::near;

#[near(serializers = [json(rename_all = "camelCase")])]
pub struct JsonOnly {
    pub first_field: u8,
}

#[near(serializers = [json(rename_all = "camelCase"), borsh])]
pub struct JsonThenBorsh {
    pub first_field: u8,
}

#[near(serializers = [borsh(use_discriminant = true), json(rename_all = "camelCase")])]
#[derive(Clone, Copy)]
pub enum BorshThenJson {
    FirstVariant = 5,
}

#[near(serializers = [json(rename_all = "camelCase"), json(deny_unknown_fields)])]
#[derive(Debug)]
pub struct JsonTwice {
    pub first_field: u8,
}

#[near(serializers = [borsh(use_discriminant = true), borsh])]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BorshArgsThenBareBorsh {
    FirstVariant = 5,
}

#[near(serializers = [borsh(use_discriminant = true), borsh(init = mark_init)])]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BorshTwice {
    FirstVariant = 5,
    SecondVariant = 9,
}

impl BorshTwice {
    fn mark_init(&mut self) {
        if *self == Self::FirstVariant {
            *self = Self::SecondVariant;
        }
    }
}

#[near(serializers = [borsh(crate = "near_sdk::borsh"), borsh(use_discriminant = true)])]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BorshExplicitCrate {
    FirstVariant = 7,
}

#[test]
fn json_args_are_applied() {
    let json = near_sdk::serde_json::to_string(&JsonOnly { first_field: 1 }).unwrap();
    assert_eq!(json, r#"{"firstField":1}"#);
}

#[test]
fn json_args_are_applied_when_borsh_follows() {
    let value = JsonThenBorsh { first_field: 1 };
    assert_eq!(near_sdk::serde_json::to_string(&value).unwrap(), r#"{"firstField":1}"#);
    assert_eq!(near_sdk::borsh::to_vec(&value).unwrap(), vec![1]);
}

#[test]
fn borsh_args_are_kept_when_json_args_follow() {
    let value = BorshThenJson::FirstVariant;
    assert_eq!(near_sdk::serde_json::to_string(&value).unwrap(), r#""firstVariant""#);
    assert_eq!(near_sdk::borsh::to_vec(&value).unwrap(), vec![5]);
}

#[test]
fn all_json_entries_are_applied() {
    let json = near_sdk::serde_json::to_string(&JsonTwice { first_field: 1 }).unwrap();
    assert_eq!(json, r#"{"firstField":1}"#);
    near_sdk::serde_json::from_str::<JsonTwice>(r#"{"firstField":1,"other":2}"#).unwrap_err();
}

#[test]
fn borsh_args_are_kept_when_bare_borsh_follows() {
    let bytes = near_sdk::borsh::to_vec(&BorshArgsThenBareBorsh::FirstVariant).unwrap();
    assert_eq!(bytes, vec![5]);
}

#[test]
fn all_borsh_entries_are_applied() {
    let bytes = near_sdk::borsh::to_vec(&BorshTwice::FirstVariant).unwrap();
    assert_eq!(bytes, vec![5]);
    let decoded: BorshTwice = near_sdk::borsh::from_slice(&bytes).unwrap();
    assert_eq!(decoded, BorshTwice::SecondVariant);
}

#[test]
fn explicit_borsh_crate_arg_is_not_duplicated() {
    let bytes = near_sdk::borsh::to_vec(&BorshExplicitCrate::FirstVariant).unwrap();
    assert_eq!(bytes, vec![7]);
}
