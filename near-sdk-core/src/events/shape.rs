use serde::ser::{Impossible, SerializeStruct, SerializeStructVariant};
use serde::{Serialize, Serializer};
use std::fmt;

pub(super) fn payload_shape<T: Serialize>(value: &T) -> PayloadShape {
    value.serialize(ShapeSerializer).unwrap_or(PayloadShape::Plain)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PayloadShape {
    Tagged,
    Unit,
    Plain,
}

#[derive(Debug)]
struct ShapeError;

impl fmt::Display for ShapeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("payload has no top-level fields")
    }
}

impl std::error::Error for ShapeError {}

impl serde::ser::Error for ShapeError {
    fn custom<T: fmt::Display>(_message: T) -> Self {
        Self
    }
}

struct ShapeSerializer;
#[derive(Default)]
struct Fields {
    has_event: bool,
    has_other: bool,
}
struct VariantFields(PayloadShape);

macro_rules! scalar {
    ($($method:ident($type:ty)),* $(,)?) => {$(
        fn $method(self, _value: $type) -> Result<PayloadShape, ShapeError> { Ok(PayloadShape::Plain) }
    )*};
}

impl Serializer for ShapeSerializer {
    type Ok = PayloadShape;
    type Error = ShapeError;
    type SerializeSeq = Impossible<PayloadShape, ShapeError>;
    type SerializeTuple = Impossible<PayloadShape, ShapeError>;
    type SerializeTupleStruct = Impossible<PayloadShape, ShapeError>;
    type SerializeTupleVariant = Impossible<PayloadShape, ShapeError>;
    type SerializeMap = Impossible<PayloadShape, ShapeError>;
    type SerializeStruct = Fields;
    type SerializeStructVariant = VariantFields;

    scalar!(
        serialize_bool(bool),
        serialize_i8(i8),
        serialize_i16(i16),
        serialize_i32(i32),
        serialize_i64(i64),
        serialize_i128(i128),
        serialize_u8(u8),
        serialize_u16(u16),
        serialize_u32(u32),
        serialize_u64(u64),
        serialize_u128(u128),
        serialize_f32(f32),
        serialize_f64(f64),
        serialize_char(char),
        serialize_str(&str),
        serialize_bytes(&[u8]),
    );

    fn serialize_none(self) -> Result<PayloadShape, ShapeError> {
        Ok(PayloadShape::Plain)
    }
    fn serialize_some<T: ?Sized + Serialize>(self, value: &T) -> Result<PayloadShape, ShapeError> {
        value.serialize(self)
    }
    fn serialize_unit(self) -> Result<PayloadShape, ShapeError> {
        Ok(PayloadShape::Unit)
    }
    fn serialize_unit_struct(self, _name: &'static str) -> Result<PayloadShape, ShapeError> {
        Ok(PayloadShape::Unit)
    }
    fn serialize_unit_variant(
        self,
        _name: &'static str,
        _index: u32,
        _variant: &'static str,
    ) -> Result<PayloadShape, ShapeError> {
        Ok(PayloadShape::Plain)
    }
    fn serialize_newtype_struct<T: ?Sized + Serialize>(
        self,
        _name: &'static str,
        value: &T,
    ) -> Result<PayloadShape, ShapeError> {
        value.serialize(self)
    }
    fn serialize_newtype_variant<T: ?Sized + Serialize>(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        _value: &T,
    ) -> Result<PayloadShape, ShapeError> {
        Ok(if variant == "event" { PayloadShape::Tagged } else { PayloadShape::Plain })
    }
    fn serialize_seq(self, _len: Option<usize>) -> Result<Self::SerializeSeq, ShapeError> {
        Err(ShapeError)
    }
    fn serialize_tuple(self, _len: usize) -> Result<Self::SerializeTuple, ShapeError> {
        Err(ShapeError)
    }
    fn serialize_tuple_struct(
        self,
        _name: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeTupleStruct, ShapeError> {
        Err(ShapeError)
    }
    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        _index: u32,
        _variant: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeTupleVariant, ShapeError> {
        Err(ShapeError)
    }
    fn serialize_map(self, _len: Option<usize>) -> Result<Self::SerializeMap, ShapeError> {
        Err(ShapeError)
    }
    fn serialize_struct(
        self,
        _name: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeStruct, ShapeError> {
        Ok(Fields::default())
    }
    fn serialize_struct_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeStructVariant, ShapeError> {
        let shape = if variant == "event" { PayloadShape::Tagged } else { PayloadShape::Plain };
        Ok(VariantFields(shape))
    }
    fn collect_str<T: ?Sized + fmt::Display>(self, _value: &T) -> Result<PayloadShape, ShapeError> {
        Ok(PayloadShape::Plain)
    }
}

impl SerializeStruct for Fields {
    type Ok = PayloadShape;
    type Error = ShapeError;

    fn serialize_field<T: ?Sized + Serialize>(
        &mut self,
        key: &'static str,
        _value: &T,
    ) -> Result<(), ShapeError> {
        if key == "event" {
            self.has_event = true;
        } else if key != "data" {
            self.has_other = true;
        }
        Ok(())
    }

    fn end(self) -> Result<PayloadShape, ShapeError> {
        Ok(if self.has_event && !self.has_other {
            PayloadShape::Tagged
        } else {
            PayloadShape::Plain
        })
    }
}

impl SerializeStructVariant for VariantFields {
    type Ok = PayloadShape;
    type Error = ShapeError;

    fn serialize_field<T: ?Sized + Serialize>(
        &mut self,
        _key: &'static str,
        _value: &T,
    ) -> Result<(), ShapeError> {
        Ok(())
    }

    fn end(self) -> Result<PayloadShape, ShapeError> {
        Ok(self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::ser::SerializeMap;
    use std::collections::BTreeMap;

    #[derive(Serialize)]
    struct EventStruct {
        event: &'static str,
        data: u64,
    }

    #[derive(Serialize)]
    struct EventOnly {
        event: &'static str,
    }

    #[derive(Serialize)]
    struct EventAndAmount {
        event: &'static str,
        amount: u64,
    }

    #[derive(Serialize)]
    struct EventAndStandard {
        event: &'static str,
        standard: &'static str,
    }

    #[derive(Serialize)]
    struct PlainStruct {
        amount: u64,
    }

    #[derive(Serialize)]
    struct UnitStruct;

    #[derive(Serialize)]
    struct Newtype(u64);

    #[derive(Serialize)]
    struct TupleStruct(u64, u64);

    #[derive(Serialize)]
    enum Variants {
        Unit,
        Newtype(u64),
        Tuple(u64, u64),
        Struct { amount: u64 },
    }

    #[derive(Serialize)]
    enum RenamedStructVariant {
        #[serde(rename = "event")]
        Payload { amount: u64 },
    }

    #[derive(Serialize)]
    enum RenamedNewtypeVariant {
        #[serde(rename = "event")]
        Payload(u64),
    }

    #[derive(Serialize)]
    enum MintedStructVariant {
        Minted { event: &'static str, amount: u64 },
    }

    struct Bytes;

    impl Serialize for Bytes {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            serializer.serialize_bytes(b"event")
        }
    }

    struct Collected;

    impl Serialize for Collected {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            serializer.collect_str(&"event")
        }
    }

    struct EntryMap;

    impl Serialize for EntryMap {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            let mut map = serializer.serialize_map(Some(2))?;
            map.serialize_entry("data", &5u64)?;
            map.serialize_entry("event", "minted")?;
            map.end()
        }
    }

    #[test]
    fn detects_tagged_structs_from_event_and_optional_data_fields() {
        assert_eq!(payload_shape(&EventStruct { event: "minted", data: 5 }), PayloadShape::Tagged);
        assert_eq!(payload_shape(&EventOnly { event: "minted" }), PayloadShape::Tagged);
        assert_eq!(
            payload_shape(&EventAndAmount { event: "minted", amount: 5 }),
            PayloadShape::Plain
        );
        assert_eq!(
            payload_shape(&EventAndStandard { event: "minted", standard: "nep999" }),
            PayloadShape::Plain
        );
        assert_eq!(payload_shape(&PlainStruct { amount: 5 }), PayloadShape::Plain);
    }

    #[test]
    fn maps_are_always_plain() {
        assert_eq!(payload_shape(&EntryMap), PayloadShape::Plain);
        let mut map = BTreeMap::new();
        map.insert("amount", 5u64);
        map.insert("event", 5u64);
        assert_eq!(payload_shape(&map), PayloadShape::Plain);
    }

    #[test]
    fn externally_tagged_variants_use_the_variant_name() {
        assert_eq!(
            payload_shape(&RenamedStructVariant::Payload { amount: 5 }),
            PayloadShape::Tagged
        );
        assert_eq!(payload_shape(&RenamedNewtypeVariant::Payload(5)), PayloadShape::Tagged);
        assert_eq!(
            payload_shape(&MintedStructVariant::Minted { event: "minted", amount: 5 }),
            PayloadShape::Plain
        );
    }

    #[test]
    fn unit_values_have_unit_shape() {
        assert_eq!(payload_shape(&()), PayloadShape::Unit);
        assert_eq!(payload_shape(&UnitStruct), PayloadShape::Unit);
    }

    #[test]
    fn other_shapes_are_plain() {
        assert_eq!(payload_shape(&false), PayloadShape::Plain);
        assert_eq!(payload_shape(&-1i8), PayloadShape::Plain);
        assert_eq!(payload_shape(&-1i16), PayloadShape::Plain);
        assert_eq!(payload_shape(&-1i32), PayloadShape::Plain);
        assert_eq!(payload_shape(&-1i64), PayloadShape::Plain);
        assert_eq!(payload_shape(&-1i128), PayloadShape::Plain);
        assert_eq!(payload_shape(&1u8), PayloadShape::Plain);
        assert_eq!(payload_shape(&1u16), PayloadShape::Plain);
        assert_eq!(payload_shape(&1u32), PayloadShape::Plain);
        assert_eq!(payload_shape(&1u64), PayloadShape::Plain);
        assert_eq!(payload_shape(&1u128), PayloadShape::Plain);
        assert_eq!(payload_shape(&1.0f32), PayloadShape::Plain);
        assert_eq!(payload_shape(&1.0f64), PayloadShape::Plain);
        assert_eq!(payload_shape(&'e'), PayloadShape::Plain);
        assert_eq!(payload_shape(&"event"), PayloadShape::Plain);
        assert_eq!(payload_shape(&Bytes), PayloadShape::Plain);
        assert_eq!(payload_shape(&Option::<u64>::None), PayloadShape::Plain);
        assert_eq!(payload_shape(&Some(5u64)), PayloadShape::Plain);
        assert_eq!(payload_shape(&Newtype(5)), PayloadShape::Plain);
        assert_eq!(payload_shape(&vec![1u64, 2]), PayloadShape::Plain);
        assert_eq!(payload_shape(&(1u64, 2u64)), PayloadShape::Plain);
        assert_eq!(payload_shape(&TupleStruct(1, 2)), PayloadShape::Plain);
        assert_eq!(payload_shape(&Variants::Unit), PayloadShape::Plain);
        assert_eq!(payload_shape(&Variants::Newtype(5)), PayloadShape::Plain);
        assert_eq!(payload_shape(&Variants::Tuple(1, 2)), PayloadShape::Plain);
        assert_eq!(payload_shape(&Variants::Struct { amount: 5 }), PayloadShape::Plain);
        assert_eq!(payload_shape(&Collected), PayloadShape::Plain);
    }
}
