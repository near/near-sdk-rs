use std::borrow::Cow;

#[cfg(feature = "serde")]
mod shape;

/// Wraps an event payload with its [NEP-297](https://github.com/near/NEPs/blob/master/neps/nep-0297.md) metadata.
///
/// `standard`, `version`, and `event` map directly to the NEP-297 fields. The payload is borrowed so
/// callers retain type safety and avoid eager serialization.
///
/// # Type Parameters
/// - `T`: Event payload that is borrowed so it can be serialized lazily. Must implement
///   `serde::Serialize` to use the serialization helpers available with the `serde` feature.
#[derive(Debug)]
pub struct Nep297Event<'a, T> {
    standard: Cow<'a, str>,
    version: Cow<'a, str>,
    event: Cow<'a, str>,
    data: Nep297EventData<'a, T>,
}

#[derive(Debug)]
enum Nep297EventData<'a, T> {
    Auto(&'a T),
    Plain(&'a T),
}

#[cfg(feature = "serde")]
impl<T: serde::Serialize> serde::Serialize for Nep297Event<'_, T> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(serde::Serialize)]
        #[serde(bound(serialize = "T: serde::Serialize"))]
        struct PlainEvent<'a, T> {
            standard: &'a str,
            version: &'a str,
            event: &'a str,
            #[serde(skip_serializing_if = "Option::is_none")]
            data: Option<&'a T>,
        }

        #[derive(serde::Serialize)]
        #[serde(bound(serialize = "T: serde::Serialize"))]
        struct TaggedEvent<'a, T> {
            standard: &'a str,
            version: &'a str,
            #[serde(flatten)]
            data: &'a T,
        }

        let data = self.data_raw();
        let payload_shape = shape::payload_shape(data);
        let is_auto = matches!(&self.data, Nep297EventData::Auto(_));
        if is_auto && payload_shape == shape::PayloadShape::Tagged {
            TaggedEvent { standard: self.standard(), version: self.version(), data }
                .serialize(serializer)
        } else {
            PlainEvent {
                standard: self.standard(),
                version: self.version(),
                event: self.event(),
                data: (payload_shape != shape::PayloadShape::Unit).then_some(data),
            }
            .serialize(serializer)
        }
    }
}

impl<'a, T> Nep297Event<'a, T> {
    /// Constructs a new NEP-297 wrapper from the provided metadata and payload.
    ///
    /// Payloads whose top-level serialized keys (struct fields or map keys) are exactly `event`
    /// and optionally `data` are flattened beside `standard` and `version`. This includes
    /// `#[near(event_json)]` enums, enums using `#[serde(tag = "event", content = "data")]`, maps
    /// such as `serde_json::json!({"event": ..., "data": ...})`, and structs that flatten such an
    /// enum with `#[serde(flatten)]`.
    ///
    /// All other payload shapes are nested under `data` and use the constructor's `event`,
    /// including externally tagged enum variants, internally tagged `#[serde(tag = "event")]`
    /// enums without `content` that serialize additional fields, and structs shaped like
    /// `{ event, amount }`. `()` and unit structs omit `data`.
    ///
    /// The payload shape is determined from the serialized value at runtime. For example, an
    /// `Option` `event` field skipped with `skip_serializing_if` does not count as an emitted field.
    /// Use [`Self::new_with_data`] to always nest non-unit payloads under `data`.
    pub fn new<S, V, E>(standard: S, version: V, event: E, data: &'a T) -> Self
    where
        S: Into<Cow<'a, str>>,
        V: Into<Cow<'a, str>>,
        E: Into<Cow<'a, str>>,
    {
        Self {
            standard: standard.into(),
            version: version.into(),
            event: event.into(),
            data: Nep297EventData::Auto(data),
        }
    }

    /// Constructs a NEP-297 wrapper that serializes the payload under `data`, except that `()` and
    /// unit structs omit the `data` field.
    pub fn new_with_data<S, V, E>(standard: S, version: V, event: E, data: &'a T) -> Self
    where
        S: Into<Cow<'a, str>>,
        V: Into<Cow<'a, str>>,
        E: Into<Cow<'a, str>>,
    {
        Self {
            standard: standard.into(),
            version: version.into(),
            event: event.into(),
            data: Nep297EventData::Plain(data),
        }
    }

    /// Returns the NEP-297 standard identifier associated with this event.
    pub fn standard(&self) -> &str {
        &self.standard
    }

    /// Returns the semantic version string declared for this event.
    pub fn version(&self) -> &str {
        &self.version
    }

    /// Returns the snake-cased event name used in the emitted log.
    pub fn event(&self) -> &str {
        &self.event
    }

    /// Returns raw payload without serializing or extracting the value stored under the `data` key.
    pub fn data_raw(&self) -> &'a T {
        match self.data {
            Nep297EventData::Auto(data) | Nep297EventData::Plain(data) => data,
        }
    }
}

#[cfg(feature = "serde")]
impl<'a, T> Nep297Event<'a, T>
where
    T: serde::Serialize,
{
    /// Serializes the payload and extracts the value stored under the `data` key, if any.
    pub fn data(&self) -> Option<serde_json::Value> {
        match serde_json::to_value(self).unwrap_or_else(|_| abort!()) {
            serde_json::Value::Object(mut map) => map.remove("data"),
            _ => None,
        }
    }

    /// Returns the event as a [`serde_json::Value`].
    ///
    /// Kept for existing callers that expect the shorter `to_json` spelling when working with
    /// NEP-297 helpers.
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::to_value(self).unwrap_or_else(|_| abort!())
    }

    /// Returns the event serialized as a JSON string.
    pub fn to_json_string(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| abort!())
    }

    /// Returns the NEAR log line that should be emitted (`EVENT_JSON:{json}`).
    pub fn to_event_log(&self) -> String {
        format!("EVENT_JSON:{}", self.to_json_string())
    }
}

/// Helper trait implemented by events that expose a NEP-297 representation.
///
/// This trait does not require `serde::Serialize`, regardless of enabled cargo features, so its
/// shape stays the same across feature combinations (feature additivity). Serialization-dependent
/// functionality (e.g. `Nep297Event::to_event_log`) is gated behind the `serde` feature and
/// bounded on `T: serde::Serialize` at the impl level instead.
pub trait AsNep297Event: Sized {
    /// Converts the event into a [`Nep297Event`] representation.
    ///
    /// Wraps the event with its NEP-297 metadata. The payload is borrowed so it can be serialized
    /// on demand without cloning.
    fn to_nep297_event(&self) -> Nep297Event<'_, Self>;
}
