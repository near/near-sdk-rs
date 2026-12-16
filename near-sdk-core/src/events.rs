use std::borrow::Cow;

/// Wraps an event payload with its [NEP-297](https://github.com/near/NEPs/blob/master/neps/nep-0297.md) metadata.
///
/// Use [`Self::new`] for plain data and [`Self::new_tagged`] for a payload that already
/// supplies its own `event` and optional `data` fields.
///
/// # Type Parameters
/// - `T`: Event payload that is borrowed so it can be serialized lazily. Must implement
///   `serde::Serialize` to use the serialization helpers available with the `serde` feature.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Nep297Event<'a, T> {
    standard: Cow<'a, str>,
    version: Cow<'a, str>,
    #[cfg_attr(feature = "serde", serde(flatten))]
    body: EventBody<'a, T>,
}

#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize), serde(untagged))]
enum EventBody<'a, T> {
    Plain {
        event: Cow<'a, str>,
        data: &'a T,
    },
    Tagged {
        #[cfg_attr(feature = "serde", serde(skip))]
        event: Cow<'a, str>,
        #[cfg_attr(feature = "serde", serde(flatten))]
        data: &'a T,
    },
}

impl<'a, T> Nep297Event<'a, T> {
    /// Emits `event` as the event name and nests the entire payload under `data`.
    ///
    /// This includes payloads with fields named `event` or `data`. A unit value serializes
    /// as `"data": null`. To preserve the previous flattening behavior for an already
    /// tagged payload, switch to [`Self::new_tagged`] with the same arguments.
    pub fn new<S, V, E>(standard: S, version: V, event: E, data: &'a T) -> Self
    where
        S: Into<Cow<'a, str>>,
        V: Into<Cow<'a, str>>,
        E: Into<Cow<'a, str>>,
    {
        Self {
            standard: standard.into(),
            version: version.into(),
            body: EventBody::Plain { event: event.into(), data },
        }
    }

    /// Flattens a tagged event alongside `standard` and `version`.
    ///
    /// Use this for enums with `#[serde(tag = "event", content = "data")]`.
    /// The payload supplies the serialized event name, including any Serde rename.
    /// The `event` argument is only used by [`Self::event`].
    pub fn new_tagged<S, V, E>(standard: S, version: V, event: E, data: &'a T) -> Self
    where
        S: Into<Cow<'a, str>>,
        V: Into<Cow<'a, str>>,
        E: Into<Cow<'a, str>>,
    {
        Self {
            standard: standard.into(),
            version: version.into(),
            body: EventBody::Tagged { event: event.into(), data },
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

    /// Returns the event name passed to the constructor.
    pub fn event(&self) -> &str {
        match &self.body {
            EventBody::Plain { event, .. } | EventBody::Tagged { event, .. } => event,
        }
    }

    /// Returns raw payload without serializing or extracting the value stored under the `data` key.
    pub fn data_raw(&self) -> &'a T {
        match self.body {
            EventBody::Plain { data, .. } | EventBody::Tagged { data, .. } => data,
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
