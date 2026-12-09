use serde::ser::{Impossible, SerializeMap, SerializeStruct, SerializeStructVariant};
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
struct VariantFields;

#[derive(Clone, Copy)]
enum KeyName {
    Event,
    Data,
    Other,
}

struct KeySerializer;
struct OtherCompound;

fn key_name(name: &str) -> KeyName {
    match name {
        "event" => KeyName::Event,
        "data" => KeyName::Data,
        _ => KeyName::Other,
    }
}

macro_rules! scalar {
    ($($method:ident($type:ty)),* $(,)?) => {$(
        fn $method(self, _value: $type) -> Result<PayloadShape, ShapeError> { Ok(PayloadShape::Plain) }
    )*};
}

macro_rules! other_key_scalar {
    ($($method:ident($type:ty)),* $(,)?) => {$(
        fn $method(self, _value: $type) -> Result<KeyName, ShapeError> { Ok(KeyName::Other) }
    )*};
}

impl Serializer for ShapeSerializer {
    type Ok = PayloadShape;
    type Error = ShapeError;
    type SerializeSeq = Impossible<PayloadShape, ShapeError>;
    type SerializeTuple = Impossible<PayloadShape, ShapeError>;
    type SerializeTupleStruct = Impossible<PayloadShape, ShapeError>;
    type SerializeTupleVariant = Impossible<PayloadShape, ShapeError>;
    type SerializeMap = Fields;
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
        _variant: &'static str,
        _value: &T,
    ) -> Result<PayloadShape, ShapeError> {
        Ok(PayloadShape::Plain)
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
        Ok(Fields::default())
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
        _variant: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeStructVariant, ShapeError> {
        Ok(VariantFields)
    }
    fn collect_str<T: ?Sized + fmt::Display>(self, _value: &T) -> Result<PayloadShape, ShapeError> {
        Ok(PayloadShape::Plain)
    }
}

impl Serializer for KeySerializer {
    type Ok = KeyName;
    type Error = ShapeError;
    type SerializeSeq = OtherCompound;
    type SerializeTuple = OtherCompound;
    type SerializeTupleStruct = OtherCompound;
    type SerializeTupleVariant = OtherCompound;
    type SerializeMap = OtherCompound;
    type SerializeStruct = OtherCompound;
    type SerializeStructVariant = OtherCompound;

    other_key_scalar!(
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
        serialize_bytes(&[u8]),
    );

    fn serialize_str(self, value: &str) -> Result<KeyName, ShapeError> {
        Ok(key_name(value))
    }

    fn serialize_none(self) -> Result<KeyName, ShapeError> {
        Ok(KeyName::Other)
    }

    fn serialize_some<T: ?Sized + Serialize>(self, value: &T) -> Result<KeyName, ShapeError> {
        value.serialize(self)
    }

    fn serialize_unit(self) -> Result<KeyName, ShapeError> {
        Ok(KeyName::Other)
    }

    fn serialize_unit_struct(self, _name: &'static str) -> Result<KeyName, ShapeError> {
        Ok(KeyName::Other)
    }

    fn serialize_unit_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
    ) -> Result<KeyName, ShapeError> {
        Ok(key_name(variant))
    }

    fn serialize_newtype_struct<T: ?Sized + Serialize>(
        self,
        _name: &'static str,
        value: &T,
    ) -> Result<KeyName, ShapeError> {
        value.serialize(self)
    }

    fn serialize_newtype_variant<T: ?Sized + Serialize>(
        self,
        _name: &'static str,
        _index: u32,
        _variant: &'static str,
        _value: &T,
    ) -> Result<KeyName, ShapeError> {
        Ok(KeyName::Other)
    }

    fn serialize_seq(self, _len: Option<usize>) -> Result<Self::SerializeSeq, ShapeError> {
        Ok(OtherCompound)
    }

    fn serialize_tuple(self, _len: usize) -> Result<Self::SerializeTuple, ShapeError> {
        Ok(OtherCompound)
    }

    fn serialize_tuple_struct(
        self,
        _name: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeTupleStruct, ShapeError> {
        Ok(OtherCompound)
    }

    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        _index: u32,
        _variant: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeTupleVariant, ShapeError> {
        Ok(OtherCompound)
    }

    fn serialize_map(self, _len: Option<usize>) -> Result<Self::SerializeMap, ShapeError> {
        Ok(OtherCompound)
    }

    fn serialize_struct(
        self,
        _name: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeStruct, ShapeError> {
        Ok(OtherCompound)
    }

    fn serialize_struct_variant(
        self,
        _name: &'static str,
        _index: u32,
        _variant: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeStructVariant, ShapeError> {
        Ok(OtherCompound)
    }

    fn collect_str<T: ?Sized + fmt::Display>(self, value: &T) -> Result<KeyName, ShapeError> {
        Ok(key_name(&value.to_string()))
    }
}

macro_rules! other_compound {
    ($trait:ident, $method:ident $(, $key:ident)?) => {
        impl serde::ser::$trait for OtherCompound {
            type Ok = KeyName;
            type Error = ShapeError;

            fn $method<T: ?Sized + Serialize>(
                &mut self,
                $($key: &'static str,)?
                _value: &T,
            ) -> Result<(), ShapeError> {
                Ok(())
            }

            fn end(self) -> Result<KeyName, ShapeError> {
                Ok(KeyName::Other)
            }
        }
    };
}

other_compound!(SerializeSeq, serialize_element);
other_compound!(SerializeTuple, serialize_element);
other_compound!(SerializeTupleStruct, serialize_field);
other_compound!(SerializeTupleVariant, serialize_field);
other_compound!(SerializeStruct, serialize_field, _key);
other_compound!(SerializeStructVariant, serialize_field, _key);

impl SerializeMap for OtherCompound {
    type Ok = KeyName;
    type Error = ShapeError;

    fn serialize_key<T: ?Sized + Serialize>(&mut self, _key: &T) -> Result<(), ShapeError> {
        Ok(())
    }

    fn serialize_value<T: ?Sized + Serialize>(&mut self, _value: &T) -> Result<(), ShapeError> {
        Ok(())
    }

    fn end(self) -> Result<KeyName, ShapeError> {
        Ok(KeyName::Other)
    }
}

impl Fields {
    fn record_key(&mut self, key: KeyName) {
        match key {
            KeyName::Event => self.has_event = true,
            KeyName::Data => {}
            KeyName::Other => self.has_other = true,
        }
    }

    fn shape(self) -> PayloadShape {
        if self.has_event && !self.has_other { PayloadShape::Tagged } else { PayloadShape::Plain }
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
        self.record_key(key_name(key));
        Ok(())
    }

    fn end(self) -> Result<PayloadShape, ShapeError> {
        Ok(self.shape())
    }
}

impl SerializeMap for Fields {
    type Ok = PayloadShape;
    type Error = ShapeError;

    fn serialize_key<T: ?Sized + Serialize>(&mut self, key: &T) -> Result<(), ShapeError> {
        self.record_key(key.serialize(KeySerializer)?);
        Ok(())
    }

    fn serialize_value<T: ?Sized + Serialize>(&mut self, _value: &T) -> Result<(), ShapeError> {
        Ok(())
    }

    fn end(self) -> Result<PayloadShape, ShapeError> {
        Ok(self.shape())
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
        Ok(PayloadShape::Plain)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
    #[serde(tag = "event", content = "data")]
    enum AdjacentEvent {
        Minted { amount: u64 },
    }

    #[derive(Serialize)]
    struct FlattenedEvent {
        #[serde(flatten)]
        event: AdjacentEvent,
    }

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

    #[derive(Ord, PartialOrd, Eq, PartialEq, Serialize)]
    enum EventVariantKey {
        #[serde(rename = "event")]
        Event,
    }

    #[derive(Ord, PartialOrd, Eq, PartialEq, Serialize)]
    struct NewtypeKey(&'static str);

    struct CollectedMap;

    impl Serialize for CollectedMap {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            let mut map = serializer.serialize_map(Some(1))?;
            map.serialize_entry(&Collected, &5u64)?;
            map.end()
        }
    }

    struct MapKey<T>(T);

    impl<T: Serialize> Serialize for MapKey<T> {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            let mut map = serializer.serialize_map(Some(1))?;
            map.serialize_entry(&self.0, &5u64)?;
            map.end()
        }
    }

    #[derive(Serialize)]
    enum NewtypeVariantKey {
        Value(u64),
    }

    #[derive(Serialize)]
    struct TupleStructKey(u64, u64);

    #[derive(Serialize)]
    enum TupleVariantKey {
        Value(u64, u64),
    }

    #[derive(Serialize)]
    struct StructKey {
        amount: u64,
    }

    #[derive(Serialize)]
    enum StructVariantKey {
        Value { amount: u64 },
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
    fn maps_use_the_same_event_and_data_rule_as_structs() {
        assert_eq!(payload_shape(&EntryMap), PayloadShape::Tagged);
        assert_eq!(payload_shape(&BTreeMap::from([("event", 5u64)])), PayloadShape::Tagged);
        assert_eq!(
            payload_shape(&BTreeMap::from([("amount", 5u64), ("event", 5u64)])),
            PayloadShape::Plain
        );
        assert_eq!(
            payload_shape(&BTreeMap::from([("standard", 5u64), ("event", 5u64)])),
            PayloadShape::Plain
        );
        assert_eq!(payload_shape(&BTreeMap::<&str, u64>::new()), PayloadShape::Plain);
        assert_eq!(payload_shape(&BTreeMap::from([(1u64, 5u64)])), PayloadShape::Plain);
    }

    #[test]
    fn map_keys_use_their_serialized_names() {
        assert_eq!(
            payload_shape(&BTreeMap::from([(EventVariantKey::Event, 5u64)])),
            PayloadShape::Tagged
        );
        assert_eq!(
            payload_shape(&BTreeMap::from([(NewtypeKey("event"), 5u64)])),
            PayloadShape::Tagged
        );
        assert_eq!(payload_shape(&BTreeMap::from([(Some("event"), 5u64)])), PayloadShape::Tagged);
        assert_eq!(payload_shape(&CollectedMap), PayloadShape::Tagged);
    }

    #[test]
    fn other_map_key_shapes_are_plain() {
        assert_eq!(payload_shape(&MapKey(None::<&str>)), PayloadShape::Plain);
        assert_eq!(payload_shape(&MapKey(())), PayloadShape::Plain);
        assert_eq!(payload_shape(&MapKey(UnitStruct)), PayloadShape::Plain);
        assert_eq!(payload_shape(&MapKey(NewtypeVariantKey::Value(5))), PayloadShape::Plain);
        assert_eq!(payload_shape(&MapKey(vec![5u64])), PayloadShape::Plain);
        assert_eq!(payload_shape(&MapKey((1u64, 2u64))), PayloadShape::Plain);
        assert_eq!(payload_shape(&MapKey(TupleStructKey(1, 2))), PayloadShape::Plain);
        assert_eq!(payload_shape(&MapKey(TupleVariantKey::Value(1, 2))), PayloadShape::Plain);
        assert_eq!(payload_shape(&MapKey(BTreeMap::from([(1u64, 2u64)]))), PayloadShape::Plain);
        assert_eq!(payload_shape(&MapKey(StructKey { amount: 5 })), PayloadShape::Plain);
        assert_eq!(
            payload_shape(&MapKey(StructVariantKey::Value { amount: 5 })),
            PayloadShape::Plain
        );
        assert_eq!(payload_shape(&MapKey(true)), PayloadShape::Plain);
        assert_eq!(payload_shape(&MapKey(-1i8)), PayloadShape::Plain);
        assert_eq!(payload_shape(&MapKey(1.0f64)), PayloadShape::Plain);
        assert_eq!(payload_shape(&MapKey('e')), PayloadShape::Plain);
        assert_eq!(payload_shape(&MapKey(Bytes)), PayloadShape::Plain);
    }

    #[test]
    fn detects_tagged_flattened_structs() {
        let payload = FlattenedEvent { event: AdjacentEvent::Minted { amount: 5 } };
        assert_eq!(payload_shape(&payload), PayloadShape::Tagged);
    }

    #[test]
    fn externally_tagged_variants_always_nest() {
        assert_eq!(
            payload_shape(&RenamedStructVariant::Payload { amount: 5 }),
            PayloadShape::Plain
        );
        assert_eq!(payload_shape(&RenamedNewtypeVariant::Payload(5)), PayloadShape::Plain);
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
