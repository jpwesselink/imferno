//! camelCase field names for the JavaScript packages (@imferno/node and
//! @imferno/wasm).
//!
//! The Rust types serialise their fields as written in Rust (snake_case) or,
//! for the parsed XML model, as the XML element names (PascalCase); that is
//! what the CLI's `--format json` prints. The JS bindings pass every value
//! through [`JsKeys`] instead, which renames struct fields with [`js_key`]
//! (`is_compliant` → `isCompliant`, `ActiveWidth` → `activeWidth`) and
//! leaves everything else alone: map keys (rule codes, file names, UUIDs),
//! enum values and variant names are data, not field names. The CPL model's
//! repeated elements become plural lists (`Segment` → `segments`).
//!
//! The renaming happens here, at the JS boundary, and nowhere else: no Cargo
//! feature changes a type's serde names, so the CLI prints the same JSON
//! whichever crates are built with it.
//!
//! One map is renamed too: an issue's `context`, whose keys are names
//! (`asset_uuid` → `assetUuid`), not data.
//!
//! [`from_js_json`] reads such a value back (for `formatReport` / `toSarif`):
//! it matches each object key against the fields the target struct declares,
//! so it accepts the JS spelling and the Rust spelling alike.
//!
//! `scripts/schema-to-dts.mjs` in `crates/imferno-napi` applies the same
//! renaming to the generated `types.d.ts`; keep the two in step.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use serde::de::{self, DeserializeOwned, IntoDeserializer, Visitor};
use serde::ser::{self, Serialize, Serializer};
use serde_json::{Map, Value};

/// Fields whose JS name is not the mechanical one: the CPL model's repeated
/// XML elements (one `<Segment>` per entry) are lists, named in the plural
/// (`Segment` → `segments`), and `WAVEPCMDescriptor` keeps its JS spelling
/// `wavePCMDescriptor`. Each name occurs once in the CPL model (a test
/// checks that the table stays one-to-one).
const JS_NAMES: &[(&str, &str)] = &[
    ("Locale", "locales"),
    ("Language", "languages"),
    ("Region", "regions"),
    ("ContentMaturityRating", "contentMaturityRatings"),
    ("EssenceDescriptor", "essenceDescriptors"),
    ("WAVEPCMDescriptor", "wavePCMDescriptor"),
    ("ContentVersion", "contentVersions"),
    ("Segment", "segments"),
    ("MarkerSequence", "markerSequences"),
    ("MainImageSequence", "mainImageSequences"),
    ("MainAudioSequence", "mainAudioSequences"),
    ("SubtitlesSequence", "subtitlesSequences"),
    (
        "HearingImpairedCaptionsSequence",
        "hearingImpairedCaptionsSequences",
    ),
    (
        "VisuallyImpairedTextSequence",
        "visuallyImpairedTextSequences",
    ),
    ("CommentarySequence", "commentarySequences"),
    ("KaraokeSequence", "karaokeSequences"),
    ("ForcedNarrativeSequence", "forcedNarrativeSequences"),
    ("IABSequence", "iabSequences"),
    ("ISXDSequence", "isxdSequences"),
    ("ExtensionSequence", "extensionSequences"),
    ("Resource", "resources"),
    ("Marker", "markers"),
];

/// The JS name of a struct field.
///
/// The CPL model's lists take their plural name from a fixed table (see
/// `JS_NAMES`); otherwise:
///
/// - `snake_case` → `camelCase` (`rule_warnings` → `ruleWarnings`);
/// - a leading capital or acronym is lowercased (`ActiveWidth` →
///   `activeWidth`, `CDCIDescriptor` → `cdciDescriptor`, `JPEG2000SubDescriptor`
///   → `jpeg2000SubDescriptor`, `InstanceUID` → `instanceUID`);
/// - anything else is kept (`isCompliant`, `$text`, `@language`, `_x`).
pub fn js_key(name: &str) -> Cow<'_, str> {
    if let Some(&(_, js)) = JS_NAMES.iter().find(|(rust, _)| *rust == name) {
        return Cow::Borrowed(js);
    }
    if name.starts_with('_') {
        return Cow::Borrowed(name);
    }
    let lower_first = name.starts_with(|c: char| c.is_ascii_uppercase());
    if !lower_first && !name.contains('_') {
        return Cow::Borrowed(name);
    }
    let mut out = String::with_capacity(name.len());
    for (i, part) in name.split('_').enumerate() {
        if i == 0 {
            out.push_str(&lower_leading_capitals(part));
        } else {
            let mut chars = part.chars();
            if let Some(c) = chars.next() {
                out.push(c.to_ascii_uppercase());
                out.push_str(chars.as_str());
            }
        }
    }
    Cow::Owned(out)
}

/// `ActiveWidth` → `activeWidth`, `CDCIDescriptor` → `cdciDescriptor`,
/// `JPEG2000Sub` → `jpeg2000Sub`, `X` → `x`.
fn lower_leading_capitals(word: &str) -> String {
    let bytes = word.as_bytes();
    let run = bytes.iter().take_while(|b| b.is_ascii_uppercase()).count();
    let lower = match run {
        0 => return word.to_string(),
        1 => 1,
        // An acronym followed by a word: the last capital starts the word.
        n if bytes.get(n).is_some_and(|b| b.is_ascii_lowercase()) => n - 1,
        n => n,
    };
    let mut out = word[..lower].to_ascii_lowercase();
    out.push_str(&word[lower..]);
    out
}

/// [`js_key`] for a `&'static str` field name. Field names are a fixed set,
/// so each renamed one is allocated once and kept.
fn js_key_static(name: &'static str) -> &'static str {
    match js_key(name) {
        Cow::Borrowed(same) => same,
        Cow::Owned(renamed) => {
            static NAMES: OnceLock<Mutex<HashMap<&'static str, &'static str>>> = OnceLock::new();
            let mut names = NAMES
                .get_or_init(Default::default)
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            names
                .entry(name)
                .or_insert_with(|| Box::leak(renamed.into_boxed_str()))
        }
    }
}

/// Struct fields holding a map whose keys are names, renamed like fields.
const NAME_MAPS: &[&str] = &["context"];

/// `asset_uuid` back from `assetUuid` (for the keys of a [`NAME_MAPS`] map).
/// Exact for snake_case names whose words start with a letter: a test checks
/// every context key in the crate.
fn rust_key(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            out.push('_');
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// `value` as a JSON value with JS field names (see the module docs).
pub fn to_js_json<T: Serialize + ?Sized>(value: &T) -> serde_json::Result<Value> {
    value.serialize(JsKeys::new(serde_json::value::Serializer))
}

/// Read a value written with JS field names (or Rust ones) back into `T`.
pub fn from_js_json<T: DeserializeOwned>(value: Value) -> serde_json::Result<T> {
    T::deserialize(JsIn(value))
}

// =============================================================================
// Serialisation: a Serializer that renames struct fields
// =============================================================================

/// Wraps a [`Serializer`] so that struct fields get their [`js_key`] names.
pub struct JsKeys<S> {
    inner: S,
    /// The value is a [`NAME_MAPS`] map: rename its keys too.
    names: bool,
}

impl<S> JsKeys<S> {
    pub fn new(inner: S) -> Self {
        Self {
            inner,
            names: false,
        }
    }
}

/// A value to serialise through [`JsKeys`].
struct Wrap<'a, T: ?Sized>(&'a T, bool);

impl<T: Serialize + ?Sized> Serialize for Wrap<'_, T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(JsKeys {
            inner: serializer,
            names: self.1,
        })
    }
}

/// A compound serialiser whose elements go through [`JsKeys`].
pub struct Compound<C> {
    inner: C,
    names: bool,
}

fn compound<C>(inner: C) -> Compound<C> {
    Compound {
        inner,
        names: false,
    }
}

macro_rules! forward {
    ($($method:ident($ty:ty)),* $(,)?) => {
        $(fn $method(self, v: $ty) -> Result<Self::Ok, Self::Error> {
            self.inner.$method(v)
        })*
    };
}

impl<S: Serializer> Serializer for JsKeys<S> {
    type Ok = S::Ok;
    type Error = S::Error;
    type SerializeSeq = Compound<S::SerializeSeq>;
    type SerializeTuple = Compound<S::SerializeTuple>;
    type SerializeTupleStruct = Compound<S::SerializeTupleStruct>;
    type SerializeTupleVariant = Compound<S::SerializeTupleVariant>;
    type SerializeMap = Compound<S::SerializeMap>;
    type SerializeStruct = Compound<S::SerializeStruct>;
    type SerializeStructVariant = Compound<S::SerializeStructVariant>;

    forward!(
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
        serialize_unit_struct(&'static str),
    );

    fn serialize_none(self) -> Result<Self::Ok, Self::Error> {
        self.inner.serialize_none()
    }
    fn serialize_unit(self) -> Result<Self::Ok, Self::Error> {
        self.inner.serialize_unit()
    }
    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Result<Self::Ok, Self::Error> {
        self.inner.serialize_some(&Wrap(value, false))
    }
    fn serialize_unit_variant(
        self,
        name: &'static str,
        index: u32,
        variant: &'static str,
    ) -> Result<Self::Ok, Self::Error> {
        self.inner.serialize_unit_variant(name, index, variant)
    }
    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        name: &'static str,
        value: &T,
    ) -> Result<Self::Ok, Self::Error> {
        self.inner
            .serialize_newtype_struct(name, &Wrap(value, false))
    }
    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        name: &'static str,
        index: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<Self::Ok, Self::Error> {
        self.inner
            .serialize_newtype_variant(name, index, variant, &Wrap(value, false))
    }
    fn serialize_seq(self, len: Option<usize>) -> Result<Self::SerializeSeq, Self::Error> {
        self.inner.serialize_seq(len).map(compound)
    }
    fn serialize_tuple(self, len: usize) -> Result<Self::SerializeTuple, Self::Error> {
        self.inner.serialize_tuple(len).map(compound)
    }
    fn serialize_tuple_struct(
        self,
        name: &'static str,
        len: usize,
    ) -> Result<Self::SerializeTupleStruct, Self::Error> {
        self.inner.serialize_tuple_struct(name, len).map(compound)
    }
    fn serialize_tuple_variant(
        self,
        name: &'static str,
        index: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<Self::SerializeTupleVariant, Self::Error> {
        self.inner
            .serialize_tuple_variant(name, index, variant, len)
            .map(compound)
    }
    fn serialize_map(self, len: Option<usize>) -> Result<Self::SerializeMap, Self::Error> {
        let names = self.names;
        self.inner
            .serialize_map(len)
            .map(|inner| Compound { inner, names })
    }
    fn serialize_struct(
        self,
        name: &'static str,
        len: usize,
    ) -> Result<Self::SerializeStruct, Self::Error> {
        self.inner.serialize_struct(name, len).map(compound)
    }
    fn serialize_struct_variant(
        self,
        name: &'static str,
        index: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<Self::SerializeStructVariant, Self::Error> {
        self.inner
            .serialize_struct_variant(name, index, variant, len)
            .map(compound)
    }
    fn is_human_readable(&self) -> bool {
        self.inner.is_human_readable()
    }
}

macro_rules! compound {
    ($trait:ident, $method:ident) => {
        impl<C: ser::$trait> ser::$trait for Compound<C> {
            type Ok = C::Ok;
            type Error = C::Error;
            fn $method<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), C::Error> {
                self.inner.$method(&Wrap(value, false))
            }
            fn end(self) -> Result<C::Ok, C::Error> {
                self.inner.end()
            }
        }
    };
}
compound!(SerializeSeq, serialize_element);
compound!(SerializeTuple, serialize_element);
compound!(SerializeTupleStruct, serialize_field);
compound!(SerializeTupleVariant, serialize_field);

impl<C: ser::SerializeMap> ser::SerializeMap for Compound<C> {
    type Ok = C::Ok;
    type Error = C::Error;
    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), C::Error> {
        if self.names {
            if let Ok(Value::String(name)) = key.serialize(serde_json::value::Serializer) {
                return self.inner.serialize_key(js_key(&name).as_ref());
            }
        }
        self.inner.serialize_key(&Wrap(key, false))
    }
    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), C::Error> {
        self.inner.serialize_value(&Wrap(value, false))
    }
    fn end(self) -> Result<C::Ok, C::Error> {
        self.inner.end()
    }
}

macro_rules! fields {
    ($trait:ident) => {
        impl<C: ser::$trait> ser::$trait for Compound<C> {
            type Ok = C::Ok;
            type Error = C::Error;
            fn serialize_field<T: Serialize + ?Sized>(
                &mut self,
                key: &'static str,
                value: &T,
            ) -> Result<(), C::Error> {
                let names = NAME_MAPS.contains(&key);
                self.inner
                    .serialize_field(js_key_static(key), &Wrap(value, names))
            }
            fn skip_field(&mut self, key: &'static str) -> Result<(), C::Error> {
                self.inner.skip_field(js_key_static(key))
            }
            fn end(self) -> Result<C::Ok, C::Error> {
                self.inner.end()
            }
        }
    };
}
fields!(SerializeStruct);
fields!(SerializeStructVariant);

// =============================================================================
// Deserialisation: map JS field names back to the struct's own
// =============================================================================

/// A JSON value whose objects are matched to struct fields by [`js_key`].
struct JsIn(Value);

/// A [`NAME_MAPS`] map, whose keys go back to their Rust names.
struct NamesIn(Value);

impl<'de> de::Deserializer<'de> for NamesIn {
    type Error = serde_json::Error;
    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> serde_json::Result<V::Value> {
        match self.0 {
            // Renamed as they are read: collecting them into a new map would
            // sort it (serde_json's map is a BTreeMap), which costs the WASM
            // build a sort instantiation of its own.
            Value::Object(map) => visitor.visit_map(MapIn {
                rust_keys: true,
                ..MapIn::new(map, &[])
            }),
            other => JsIn(other).deserialize_any(visitor),
        }
    }
    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf option unit unit_struct newtype_struct seq tuple
        tuple_struct map struct enum identifier ignored_any
    }
}

impl<'de> de::Deserializer<'de> for JsIn {
    type Error = serde_json::Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> serde_json::Result<V::Value> {
        match self.0 {
            Value::Object(map) => visitor.visit_map(MapIn::new(map, &[])),
            Value::Array(items) => visitor.visit_seq(SeqIn(items.into_iter())),
            // Scalars are visited here rather than handed to `Value`'s own
            // Deserializer: that one would instantiate every visitor a second
            // time (for its map and sequence types), which doubles the
            // deserialisation code in the WASM build.
            Value::Null => visitor.visit_unit(),
            Value::Bool(b) => visitor.visit_bool(b),
            Value::Number(n) => {
                if let Some(u) = n.as_u64() {
                    visitor.visit_u64(u)
                } else if let Some(i) = n.as_i64() {
                    visitor.visit_i64(i)
                } else {
                    visitor.visit_f64(n.as_f64().unwrap_or(f64::NAN))
                }
            }
            Value::String(s) => visitor.visit_string(s),
        }
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> serde_json::Result<V::Value> {
        match self.0 {
            Value::Null => visitor.visit_none(),
            other => visitor.visit_some(JsIn(other)),
        }
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        visitor: V,
    ) -> serde_json::Result<V::Value> {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        fields: &'static [&'static str],
        visitor: V,
    ) -> serde_json::Result<V::Value> {
        match self.0 {
            Value::Object(map) => visitor.visit_map(MapIn::new(map, fields)),
            other => JsIn(other).deserialize_any(visitor),
        }
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        name: &'static str,
        variants: &'static [&'static str],
        visitor: V,
    ) -> serde_json::Result<V::Value> {
        match self.0 {
            Value::String(variant) => visitor.visit_enum(EnumIn {
                variant,
                value: None,
            }),
            Value::Object(map) if map.len() == 1 => {
                let (variant, value) = map.into_iter().next().expect("one entry");
                visitor.visit_enum(EnumIn {
                    variant,
                    value: Some(value),
                })
            }
            other => Err(de::Error::invalid_type(
                unexpected(&other),
                &format!("an enum {name} (one of {variants:?})").as_str(),
            )),
        }
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf unit unit_struct seq tuple tuple_struct map identifier
        ignored_any
    }
}

fn unexpected(value: &Value) -> de::Unexpected<'_> {
    match value {
        Value::Null => de::Unexpected::Unit,
        Value::Bool(b) => de::Unexpected::Bool(*b),
        Value::Number(_) => de::Unexpected::Other("a number"),
        Value::String(s) => de::Unexpected::Str(s),
        Value::Array(_) => de::Unexpected::Seq,
        Value::Object(_) => de::Unexpected::Map,
    }
}

struct SeqIn(std::vec::IntoIter<Value>);

impl<'de> de::SeqAccess<'de> for SeqIn {
    type Error = serde_json::Error;
    fn next_element_seed<T: de::DeserializeSeed<'de>>(
        &mut self,
        seed: T,
    ) -> serde_json::Result<Option<T::Value>> {
        self.0.next().map(|v| seed.deserialize(JsIn(v))).transpose()
    }
    fn size_hint(&self) -> Option<usize> {
        Some(self.0.len())
    }
}

/// An object's entries; keys that name a field of `fields` in its JS
/// spelling are given the field's own name.
struct MapIn {
    entries: serde_json::map::IntoIter,
    fields: &'static [&'static str],
    value: Option<Value>,
    /// The pending value is a [`NAME_MAPS`] map.
    names: bool,
    /// This is a [`NAME_MAPS`] map: its keys go back to their Rust names.
    rust_keys: bool,
}

impl MapIn {
    fn new(map: Map<String, Value>, fields: &'static [&'static str]) -> Self {
        Self {
            entries: map.into_iter(),
            fields,
            value: None,
            names: false,
            rust_keys: false,
        }
    }
}

impl<'de> de::MapAccess<'de> for MapIn {
    type Error = serde_json::Error;
    fn next_key_seed<K: de::DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> serde_json::Result<Option<K::Value>> {
        let Some((key, value)) = self.entries.next() else {
            return Ok(None);
        };
        self.value = Some(value);
        let key = if self.rust_keys {
            rust_key(&key)
        } else if self.fields.contains(&key.as_str()) {
            key
        } else {
            match self.fields.iter().find(|f| js_key(f) == key) {
                Some(field) => (*field).to_string(),
                None => key,
            }
        };
        self.names = !self.fields.is_empty() && NAME_MAPS.contains(&key.as_str());
        seed.deserialize(KeyIn(key)).map(Some)
    }
    fn next_value_seed<V: de::DeserializeSeed<'de>>(
        &mut self,
        seed: V,
    ) -> serde_json::Result<V::Value> {
        let value = self
            .value
            .take()
            .ok_or_else(|| de::Error::custom("value requested before key"))?;
        if self.names {
            seed.deserialize(NamesIn(value))
        } else {
            seed.deserialize(JsIn(value))
        }
    }
    fn size_hint(&self) -> Option<usize> {
        Some(self.entries.len())
    }
}

/// An object key: a string, or a number written as one (`HashMap<u32, _>`).
struct KeyIn(String);

macro_rules! key_number {
    ($($method:ident $visit:ident $ty:ty),*) => {
        $(fn $method<V: Visitor<'de>>(self, visitor: V) -> serde_json::Result<V::Value> {
            match self.0.parse::<$ty>() {
                Ok(n) => visitor.$visit(n),
                Err(_) => visitor.visit_string(self.0),
            }
        })*
    };
}

impl<'de> de::Deserializer<'de> for KeyIn {
    type Error = serde_json::Error;
    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> serde_json::Result<V::Value> {
        visitor.visit_string(self.0)
    }
    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        visitor: V,
    ) -> serde_json::Result<V::Value> {
        visitor.visit_newtype_struct(self)
    }
    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _name: &'static str,
        _variants: &'static [&'static str],
        visitor: V,
    ) -> serde_json::Result<V::Value> {
        visitor.visit_enum(self.0.into_deserializer())
    }
    key_number!(
        deserialize_i8 visit_i8 i8, deserialize_i16 visit_i16 i16,
        deserialize_i32 visit_i32 i32, deserialize_i64 visit_i64 i64,
        deserialize_u8 visit_u8 u8, deserialize_u16 visit_u16 u16,
        deserialize_u32 visit_u32 u32, deserialize_u64 visit_u64 u64
    );
    serde::forward_to_deserialize_any! {
        bool i128 u128 f32 f64 char str string bytes byte_buf option unit
        unit_struct seq tuple tuple_struct map struct identifier ignored_any
    }
}

/// An enum: its variant name and, unless it is a unit variant, the payload.
struct EnumIn {
    variant: String,
    value: Option<Value>,
}

impl<'de> de::EnumAccess<'de> for EnumIn {
    type Error = serde_json::Error;
    type Variant = VariantIn;
    fn variant_seed<V: de::DeserializeSeed<'de>>(
        self,
        seed: V,
    ) -> serde_json::Result<(V::Value, VariantIn)> {
        let variant = seed.deserialize(KeyIn(self.variant))?;
        Ok((variant, VariantIn(self.value)))
    }
}

struct VariantIn(Option<Value>);

impl<'de> de::VariantAccess<'de> for VariantIn {
    type Error = serde_json::Error;
    fn unit_variant(self) -> serde_json::Result<()> {
        match self.0 {
            None | Some(Value::Null) => Ok(()),
            Some(_) => Err(de::Error::invalid_type(
                de::Unexpected::Map,
                &"a unit variant",
            )),
        }
    }
    fn newtype_variant_seed<T: de::DeserializeSeed<'de>>(
        self,
        seed: T,
    ) -> serde_json::Result<T::Value> {
        seed.deserialize(JsIn(self.0.unwrap_or(Value::Null)))
    }
    fn tuple_variant<V: Visitor<'de>>(
        self,
        _len: usize,
        visitor: V,
    ) -> serde_json::Result<V::Value> {
        de::Deserializer::deserialize_seq(JsIn(self.0.unwrap_or(Value::Null)), visitor)
    }
    fn struct_variant<V: Visitor<'de>>(
        self,
        fields: &'static [&'static str],
        visitor: V,
    ) -> serde_json::Result<V::Value> {
        de::Deserializer::deserialize_struct(
            JsIn(self.0.unwrap_or(Value::Null)),
            "",
            fields,
            visitor,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_names() {
        for (rust, js) in [
            ("is_compliant", "isCompliant"),
            ("rule_warnings", "ruleWarnings"),
            ("app2e_spec", "app2eSpec"),
            ("isCompliant", "isCompliant"),
            ("ActiveWidth", "activeWidth"),
            ("Id", "id"),
            ("X", "x"),
            ("CDCIDescriptor", "cdciDescriptor"),
            ("JPEG2000SubDescriptor", "jpeg2000SubDescriptor"),
            ("InstanceUID", "instanceUID"),
            ("$text", "$text"),
            ("@language", "@language"),
            ("_private", "_private"),
        ] {
            assert_eq!(js_key(rust), js, "{rust}");
        }
    }

    #[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
    struct Inner {
        rule_code: String,
        #[serde(rename = "ActiveWidth")]
        active_width: Option<u32>,
    }

    #[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
    enum Kind {
        Plain,
        Other(String),
        Shaped { edit_rate: u32 },
    }

    #[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
    struct Outer {
        is_compliant: bool,
        by_file: HashMap<String, Inner>,
        by_number: HashMap<u32, String>,
        kinds: Vec<Kind>,
        context: HashMap<String, String>,
    }

    fn sample() -> Outer {
        Outer {
            is_compliant: true,
            by_file: HashMap::from([(
                "CPL_some_file.xml".to_string(),
                Inner {
                    rule_code: "ST2067-3:2016:7.2/SegmentDuration".into(),
                    active_width: Some(1920),
                },
            )]),
            by_number: HashMap::from([(7, "seven".into())]),
            kinds: vec![
                Kind::Plain,
                Kind::Other("x_y".into()),
                Kind::Shaped { edit_rate: 24 },
            ],
            context: HashMap::from([("asset_uuid".to_string(), "u".to_string())]),
        }
    }

    #[test]
    fn renames_fields_but_not_map_keys_or_variants() {
        let js = to_js_json(&sample()).unwrap();
        assert_eq!(
            js,
            serde_json::json!({
                "isCompliant": true,
                "byFile": {"CPL_some_file.xml": {
                    "ruleCode": "ST2067-3:2016:7.2/SegmentDuration",
                    "activeWidth": 1920,
                }},
                "byNumber": {"7": "seven"},
                "kinds": ["Plain", {"Other": "x_y"}, {"Shaped": {"editRate": 24}}],
                "context": {"assetUuid": "u"},
            })
        );
    }

    /// A full result for a real package: no snake_case key anywhere, and it
    /// reads back to the same value.
    #[test]
    fn package_result_round_trips() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-data/MERIDIAN_161006");
        let files = crate::package::read_dir(&dir).expect("read test package");
        let options = crate::package::ValidationOptions {
            skip_disk_checks: true,
            ..Default::default()
        };
        let result = crate::package::validate_package(files, &options);
        let js = to_js_json(&result).unwrap();

        fn snake_keys(v: &Value, path: &str, out: &mut Vec<String>) {
            match v {
                Value::Object(map) => {
                    for (k, v) in map {
                        if k.contains('_')
                            && k.chars()
                                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
                        {
                            out.push(format!("{path}.{k}"));
                        }
                        snake_keys(v, &format!("{path}.{k}"), out);
                    }
                }
                Value::Array(items) => items.iter().for_each(|v| snake_keys(v, path, out)),
                _ => {}
            }
        }
        let mut found = Vec::new();
        snake_keys(&js, "", &mut found);
        assert!(found.is_empty(), "snake_case keys: {found:?}");
        assert!(js["validation"].get("isCompliant").is_some());

        let back = crate::package::ValidationResult::from_json(js.clone()).unwrap();
        assert_eq!(to_js_json(&back).unwrap(), js);
    }

    #[test]
    fn reads_both_spellings_back() {
        let js = to_js_json(&sample()).unwrap();
        assert_eq!(from_js_json::<Outer>(js).unwrap(), sample());
        let rust = serde_json::to_value(sample()).unwrap();
        assert_eq!(from_js_json::<Outer>(rust).unwrap(), sample());
    }

    /// Every `context` key the crate writes comes back from its JS spelling
    /// unchanged (a word starting with a digit, as in `st2067_2_edition`,
    /// would lose its underscore). The keys are collected from the source:
    /// string literals passed to `with_context` or `context.insert`, plus
    /// the named constants used there.
    #[test]
    fn context_keys_round_trip() {
        fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(dir).expect("read src dir") {
                let path = entry.expect("dir entry").path();
                if path.is_dir() {
                    walk(&path, out);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    out.push(path);
                }
            }
        }
        let mut files = Vec::new();
        walk(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut files,
        );
        let call = regex::Regex::new(r#"(?:with_context|context\.insert)\(\s*([^,)]+)"#).unwrap();
        let mut keys = std::collections::BTreeSet::new();
        let mut unknown = Vec::new();
        for file in &files {
            let text = std::fs::read_to_string(file).expect("read source");
            for cap in call.captures_iter(&text) {
                let arg = cap[1].trim();
                if let Some(lit) = arg.strip_prefix('"') {
                    keys.insert(lit.split('"').next().unwrap_or_default().to_string());
                } else if arg.ends_with("FOR_EDITION") {
                    keys.insert(crate::dsig::profile::FOR_EDITION.to_string());
                } else if !matches!(arg, "mut self" | "key.into()" | "key.into(") {
                    unknown.push(format!("{}: {arg}", file.display()));
                }
            }
        }
        assert!(
            unknown.is_empty(),
            "context keys this test cannot read: {unknown:?}"
        );
        assert!(keys.len() > 10, "too few context keys found: {keys:?}");
        for key in &keys {
            assert_eq!(&rust_key(&js_key(key)), key, "context key {key}");
        }
    }

    #[test]
    fn js_names_are_one_to_one() {
        for (i, (rust, js)) in JS_NAMES.iter().enumerate() {
            for (other_rust, other_js) in &JS_NAMES[i + 1..] {
                assert_ne!(rust, other_rust);
                assert_ne!(js, other_js);
            }
            assert_eq!(js_key(rust), *js);
        }
    }
}
