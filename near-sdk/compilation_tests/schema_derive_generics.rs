//! Types with generic bounds, defaults and const parameters can derive `NearSchema`.

use near_sdk::NearSchema;
use near_sdk::borsh::BorshSchema;
use near_sdk::schemars::JsonSchema;

#[derive(NearSchema)]
#[abi(json, borsh)]
struct WithBounds<T: Clone + ToString> {
    field: T,
}

#[derive(NearSchema)]
#[abi(json, borsh)]
struct WithDefault<T = u8> {
    field: T,
}

#[derive(NearSchema)]
#[abi(borsh)]
struct WithConst<const N: usize> {
    field: [u8; N],
}

#[derive(NearSchema)]
#[abi(json)]
struct WithWhere<const N: usize>
where
    [u8; N]: JsonSchema,
{
    field: [u8; N],
}

#[derive(NearSchema)]
#[abi(json)]
enum MixedEnum<'a, T: Clone + 'a, const N: usize = 2> {
    Borrowed(&'a str),
    Nested { field: T },
}

fn json_name<T: JsonSchema>() -> String {
    T::schema_name()
}

fn borsh_name<T: BorshSchema>() -> String {
    T::declaration()
}

fn main() {
    assert_eq!(json_name::<WithBounds<u8>>(), "WithBounds_for_uint8");
    assert_eq!(borsh_name::<WithBounds<u8>>(), "WithBounds<u8>");

    assert_eq!(json_name::<WithDefault>(), "WithDefault_for_uint8");
    assert_eq!(borsh_name::<WithDefault<String>>(), "WithDefault<String>");

    assert_eq!(borsh_name::<WithConst<4>>(), "WithConst");
    assert_eq!(json_name::<WithWhere<4>>(), "WithWhere_for_4");

    assert_eq!(json_name::<MixedEnum<'static, u8>>(), "MixedEnum_for_uint8_and_2");
}
