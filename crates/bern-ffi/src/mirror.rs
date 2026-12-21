//! Compact mirrored state for incremental `#[keyed]` list patches.
//!
//! Only `#[keyed]` list fields are retained between updates, and only as an
//! ordered `(key, 128-bit digest)` vector. Non-keyed fields consume zero bytes
//! in the mirror.

use bern_protocol::{ProtocolDescriptor, StateField, Type, TypeTable, Value, Writer, encode};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Compact mirror of the frontend's last known engine state.
pub(crate) struct MirroredSnapshot {
    pub(crate) revision: u64,
    /// Ordered `(key, 128-bit hash)` digests for `#[keyed]` list fields only.
    pub(crate) keyed_fields: BTreeMap<usize, KeyedDigest>,
}

/// Compact digest of a `#[keyed]` record list whose keys are all valid and
/// unique.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum KeyedDigest {
    Int(Vec<(i64, [u8; 16])>),
    Text(Vec<(Box<str>, [u8; 16])>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum KeyKind {
    Int,
    Text,
}

enum ListSegment {
    Copy { start: usize, len: usize },
    Items { start: usize, len: usize },
}

/// Build the initial compact mirror from a full state snapshot.
/// Non-keyed fields are ignored completely.
pub(crate) fn build_keyed_mirrors(
    descriptor: &ProtocolDescriptor,
    values: &[Value],
) -> BTreeMap<usize, KeyedDigest> {
    let mut keyed_fields = BTreeMap::new();
    for (index, (field, value)) in descriptor.state.iter().zip(values).enumerate() {
        let Some((key_index, kind)) = keyed_list_spec(field, &descriptor.types) else {
            continue;
        };
        let Value::List(items) = value else {
            continue;
        };
        if let Some(digest) = digest_keyed_list(items, key_index, kind) {
            keyed_fields.insert(index, digest);
        }
    }
    keyed_fields
}

/// Encode a state field update and, when `mirrored` is present, update its
/// compact `#[keyed]` digest in the same pass.
///
/// The emitted bytes are bit-for-bit identical to
/// `bern_protocol::encode_state_field`:
/// - Non-keyed fields: `encode(value, ...)`.
/// - Keyed fields: `0` + full list, or `1` + `next_len` + `segments` (`Copy` /
///   `Items`).
pub(crate) fn encode_state_field_mirrored(
    field_index: usize,
    mirrored: Option<&mut BTreeMap<usize, KeyedDigest>>,
    value: &Value,
    field: &StateField,
    types: &TypeTable,
    writer: &mut Writer,
) {
    if field.keyed.is_none() {
        encode(value, &field.ty, types, writer);
        return;
    }
    let (Type::List { inner }, Value::List(next_items)) = (&field.ty, value) else {
        if let Some(map) = mirrored {
            map.remove(&field_index);
        }
        writer.u8(0);
        encode(value, &field.ty, types, writer);
        return;
    };
    let Some((key_index, kind)) = keyed_list_spec(field, types) else {
        if let Some(map) = mirrored {
            map.remove(&field_index);
        }
        writer.u8(0);
        encode(value, &field.ty, types, writer);
        return;
    };
    let Some(map) = mirrored else {
        writer.u8(0);
        encode(value, &field.ty, types, writer);
        return;
    };
    let prev = map.remove(&field_index);
    if next_items.is_empty() {
        writer.u8(0);
        encode(value, &field.ty, types, writer);
        return;
    }
    let (segments, next_digest) = match (prev, kind) {
        (Some(KeyedDigest::Int(prev_entries)), KeyKind::Int) => {
            patch_and_digest_int(&prev_entries, next_items, key_index)
        }
        (Some(KeyedDigest::Text(prev_entries)), KeyKind::Text) => {
            patch_and_digest_text(&prev_entries, next_items, key_index)
        }
        _ => (None, digest_keyed_list(next_items, key_index, kind)),
    };
    if let Some(digest) = next_digest {
        map.insert(field_index, digest);
    }
    if let Some(segments) = segments {
        writer.u8(1);
        writer.u32(next_items.len() as u32);
        writer.u32(segments.len() as u32);
        for segment in segments {
            match segment {
                ListSegment::Copy { start, len } => {
                    writer.u8(0);
                    writer.u32(start as u32);
                    writer.u32(len as u32);
                }
                ListSegment::Items { start, len } => {
                    writer.u8(1);
                    writer.u32(len as u32);
                    for item in &next_items[start..start + len] {
                        encode(item, inner, types, writer);
                    }
                }
            }
        }
    } else {
        writer.u8(0);
        encode(value, &field.ty, types, writer);
    }
}

fn keyed_list_spec(field: &StateField, types: &TypeTable) -> Option<(usize, KeyKind)> {
    let key_name = field.keyed.as_deref()?;
    let Type::List { inner } = &field.ty else {
        return None;
    };
    let Type::Record { name } = inner.as_ref() else {
        return None;
    };
    let def = types.record_def(name)?;
    let key_index = def.field_index(key_name)?;
    let kind = match def.fields.get(key_index)?.ty {
        Type::Int => KeyKind::Int,
        Type::Text => KeyKind::Text,
        _ => return None,
    };
    Some((key_index, kind))
}

fn item_int_key(item: &Value, key_index: usize) -> Option<i64> {
    let Value::Record(fields) = item else {
        return None;
    };
    match fields.get(key_index)? {
        Value::Int(id) => Some(*id),
        _ => None,
    }
}

fn item_text_key(item: &Value, key_index: usize) -> Option<&str> {
    let Value::Record(fields) = item else {
        return None;
    };
    match fields.get(key_index)? {
        Value::Text(id) => Some(id.as_str()),
        _ => None,
    }
}

fn digest_keyed_list(items: &[Value], key_index: usize, kind: KeyKind) -> Option<KeyedDigest> {
    if items.is_empty() {
        return None;
    }
    match kind {
        KeyKind::Int => {
            let mut seen = HashSet::with_capacity(items.len());
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                let key = item_int_key(item, key_index)?;
                if !seen.insert(key) {
                    return None;
                }
                let hash = hash_value(item)?;
                out.push((key, hash));
            }
            Some(KeyedDigest::Int(out))
        }
        KeyKind::Text => {
            let mut seen = HashSet::with_capacity(items.len());
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                let key = item_text_key(item, key_index)?;
                if !seen.insert(key) {
                    return None;
                }
                let hash = hash_value(item)?;
                out.push((key.into(), hash));
            }
            Some(KeyedDigest::Text(out))
        }
    }
}

fn push_segment(segments: &mut Vec<ListSegment>, unchanged: Option<usize>, next_index: usize) {
    if let Some(old_index) = unchanged {
        match segments.last_mut() {
            Some(ListSegment::Copy { start, len }) if *start + *len == old_index => {
                *len += 1;
            }
            _ => segments.push(ListSegment::Copy {
                start: old_index,
                len: 1,
            }),
        }
    } else {
        match segments.last_mut() {
            Some(ListSegment::Items { start, len }) if *start + *len == next_index => {
                *len += 1;
            }
            _ => segments.push(ListSegment::Items {
                start: next_index,
                len: 1,
            }),
        }
    }
}

fn patch_and_digest_int(
    prev_entries: &[(i64, [u8; 16])],
    next_items: &[Value],
    key_index: usize,
) -> (Option<Vec<ListSegment>>, Option<KeyedDigest>) {
    let mut by_key: HashMap<i64, (usize, [u8; 16])> = HashMap::with_capacity(prev_entries.len());
    for (index, &(key, hash)) in prev_entries.iter().enumerate() {
        by_key.insert(key, (index, hash));
    }
    let mut segments = Vec::new();
    let mut copied = 0usize;
    let mut seen = HashSet::with_capacity(next_items.len());
    let mut next_entries = Vec::with_capacity(next_items.len());
    let mut next_valid = true;

    for (next_index, item) in next_items.iter().enumerate() {
        let key = item_int_key(item, key_index);
        let hash = hash_value(item);
        let unchanged = match (key, hash) {
            (Some(k), Some(h)) => by_key
                .get(&k)
                .filter(|&&(_, old_hash)| old_hash == h)
                .map(|&(old_index, _)| old_index),
            _ => None,
        };
        if unchanged.is_some() {
            copied += 1;
        }
        push_segment(&mut segments, unchanged, next_index);
        if next_valid {
            match (key, hash) {
                (Some(k), Some(h)) if seen.insert(k) => next_entries.push((k, h)),
                _ => {
                    next_valid = false;
                    next_entries.clear();
                }
            }
        }
    }

    let patch = (copied > 0 && segments.len() <= copied).then_some(segments);
    let digest = next_valid.then_some(KeyedDigest::Int(next_entries));
    (patch, digest)
}

fn patch_and_digest_text(
    prev_entries: &[(Box<str>, [u8; 16])],
    next_items: &[Value],
    key_index: usize,
) -> (Option<Vec<ListSegment>>, Option<KeyedDigest>) {
    let mut by_key: HashMap<&str, (usize, [u8; 16])> = HashMap::with_capacity(prev_entries.len());
    for (index, (key, hash)) in prev_entries.iter().enumerate() {
        by_key.insert(key.as_ref(), (index, *hash));
    }
    let mut segments = Vec::new();
    let mut copied = 0usize;
    let mut seen: HashSet<&str> = HashSet::with_capacity(next_items.len());
    let mut next_entries: Vec<(Box<str>, [u8; 16])> = Vec::with_capacity(next_items.len());
    let mut next_valid = true;

    for (next_index, item) in next_items.iter().enumerate() {
        let key = item_text_key(item, key_index);
        let hash = hash_value(item);
        let unchanged = match (key, hash) {
            (Some(k), Some(h)) => by_key
                .get(k)
                .filter(|&&(_, old_hash)| old_hash == h)
                .map(|&(old_index, _)| old_index),
            _ => None,
        };
        if unchanged.is_some() {
            copied += 1;
        }
        push_segment(&mut segments, unchanged, next_index);
        if next_valid {
            match (key, hash) {
                (Some(k), Some(h)) if seen.insert(k) => next_entries.push((k.into(), h)),
                _ => {
                    next_valid = false;
                    next_entries.clear();
                }
            }
        }
    }

    let patch = (copied > 0 && segments.len() <= copied).then_some(segments);
    let digest = next_valid.then_some(KeyedDigest::Text(next_entries));
    (patch, digest)
}

/// Deterministic 128-bit structural hash of `value` matching `Value::PartialEq`
/// semantics (`-0.0 == +0.0`; returns `None` if a non-finite `NaN` is present).
fn hash_value(value: &Value) -> Option<[u8; 16]> {
    let mut hasher = SipHash13_128::new();
    feed_value(&mut hasher, value).then(|| hasher.finish())
}

fn feed_value(hasher: &mut SipHash13_128, value: &Value) -> bool {
    match value {
        Value::Unit => {
            hasher.write(&[0]);
            true
        }
        Value::Bool(v) => {
            hasher.write(&[1, u8::from(*v)]);
            true
        }
        Value::Int(v) => {
            hasher.write(&[2]);
            hasher.write(&v.to_le_bytes());
            true
        }
        Value::Float(v) => {
            if v.is_nan() {
                return false;
            }
            // Match Rust `f64::PartialEq`, where `-0.0 == 0.0`.
            let bits = if *v == 0.0 {
                0.0f64.to_bits()
            } else {
                v.to_bits()
            };
            hasher.write(&[3]);
            hasher.write(&bits.to_le_bytes());
            true
        }
        Value::Text(s) => {
            hasher.write(&[4]);
            hasher.write(&(s.len() as u64).to_le_bytes());
            hasher.write(s.as_bytes());
            true
        }
        Value::Enum { variant, fields } => {
            hasher.write(&[5]);
            hasher.write(&variant.to_le_bytes());
            hasher.write(&(fields.len() as u64).to_le_bytes());
            for field in fields {
                if !feed_value(hasher, field) {
                    return false;
                }
            }
            true
        }
        Value::Optional(None) => {
            hasher.write(&[6]);
            true
        }
        Value::Optional(Some(inner)) => {
            hasher.write(&[7]);
            feed_value(hasher, inner)
        }
        Value::Record(fields) => {
            hasher.write(&[8]);
            hasher.write(&(fields.len() as u64).to_le_bytes());
            for field in fields {
                if !feed_value(hasher, field) {
                    return false;
                }
            }
            true
        }
        Value::List(items) => {
            hasher.write(&[9]);
            hasher.write(&(items.len() as u64).to_le_bytes());
            for item in items {
                if !feed_value(hasher, item) {
                    return false;
                }
            }
            true
        }
    }
}

/// Streaming SipHash-1-3-128 (Aumasson & Bernstein) with fixed deterministic keys.
struct SipHash13_128 {
    v0: u64,
    v1: u64,
    v2: u64,
    v3: u64,
    buf: [u8; 8],
    buf_len: usize,
    total_len: u64,
}

impl SipHash13_128 {
    const K0: u64 = 0x243f_6a88_85a3_08d3;
    const K1: u64 = 0x1319_8a2e_0370_7344;

    fn new() -> Self {
        Self {
            v0: Self::K0 ^ 0x736f_6d65_7073_6575,
            v1: Self::K1 ^ 0x646f_7261_6e64_6f6d ^ 0xee,
            v2: Self::K0 ^ 0x6c79_6765_6e65_7261,
            v3: Self::K1 ^ 0x7465_6462_7974_6573,
            buf: [0; 8],
            buf_len: 0,
            total_len: 0,
        }
    }

    #[inline(always)]
    fn sipround(&mut self) {
        self.v0 = self.v0.wrapping_add(self.v1);
        self.v1 = self.v1.rotate_left(13);
        self.v1 ^= self.v0;
        self.v0 = self.v0.rotate_left(32);
        self.v2 = self.v2.wrapping_add(self.v3);
        self.v3 = self.v3.rotate_left(16);
        self.v3 ^= self.v2;
        self.v0 = self.v0.wrapping_add(self.v3);
        self.v3 = self.v3.rotate_left(21);
        self.v3 ^= self.v0;
        self.v2 = self.v2.wrapping_add(self.v1);
        self.v1 = self.v1.rotate_left(17);
        self.v1 ^= self.v2;
        self.v2 = self.v2.rotate_left(32);
    }

    #[inline(always)]
    fn compress(&mut self, m: u64) {
        self.v3 ^= m;
        self.sipround();
        self.v0 ^= m;
    }

    fn write(&mut self, mut bytes: &[u8]) {
        self.total_len = self.total_len.wrapping_add(bytes.len() as u64);
        if self.buf_len > 0 {
            let take = (8 - self.buf_len).min(bytes.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&bytes[..take]);
            self.buf_len += take;
            bytes = &bytes[take..];
            if self.buf_len == 8 {
                let m = u64::from_le_bytes(self.buf);
                self.compress(m);
                self.buf_len = 0;
            }
        }
        let (chunks, rem) = bytes.as_chunks::<8>();
        for &chunk in chunks {
            let m = u64::from_le_bytes(chunk);
            self.compress(m);
        }
        if !rem.is_empty() {
            self.buf[..rem.len()].copy_from_slice(rem);
            self.buf_len = rem.len();
        }
    }

    fn finish(mut self) -> [u8; 16] {
        let mut b = (self.total_len & 0xff) << 56;
        for (i, &byte) in self.buf[..self.buf_len].iter().enumerate() {
            b |= (byte as u64) << (i * 8);
        }
        self.compress(b);

        self.v2 ^= 0xee;
        self.sipround();
        self.sipround();
        self.sipround();
        let h0 = self.v0 ^ self.v1 ^ self.v2 ^ self.v3;

        self.v1 ^= 0xdd;
        self.sipround();
        self.sipround();
        self.sipround();
        let h1 = self.v0 ^ self.v1 ^ self.v2 ^ self.v3;

        let mut out = [0u8; 16];
        out[..8].copy_from_slice(&h0.to_le_bytes());
        out[8..].copy_from_slice(&h1.to_le_bytes());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bern_protocol::{
        DESCRIPTOR_VERSION, FieldDef, Reader, RecordDef, decode_state_field, encode_state_field,
    };

    fn assert_matches_reference(
        field_index: usize,
        mirror: &mut BTreeMap<usize, KeyedDigest>,
        prev: Option<&Value>,
        next: &Value,
        field: &StateField,
        types: &TypeTable,
    ) {
        let mut expected = Writer::new();
        encode_state_field(prev, next, field, types, &mut expected);

        let mut actual = Writer::new();
        encode_state_field_mirrored(field_index, Some(mirror), next, field, types, &mut actual);

        assert_eq!(
            actual.bytes, expected.bytes,
            "mirrored encoding must be bit-identical to reference codec"
        );
        let mut reader = Reader::new(&actual.bytes);
        let decoded = decode_state_field(prev, field, types, &mut reader).unwrap();
        assert_eq!(&decoded, next);
        assert!(reader.is_finished());
    }

    #[test]
    fn keyed_list_patch_matches_protocol_codec_for_add_edit_delete_reorder_and_duplicates() {
        let types = TypeTable {
            enums: vec![],
            records: vec![
                RecordDef {
                    name: "IntItem".into(),
                    fields: vec![
                        FieldDef {
                            name: "id".into(),
                            ty: Type::Int,
                            doc: String::new(),
                            content: false,
                        },
                        FieldDef {
                            name: "label".into(),
                            ty: Type::Text,
                            doc: String::new(),
                            content: true,
                        },
                        FieldDef {
                            name: "score".into(),
                            ty: Type::Float,
                            doc: String::new(),
                            content: false,
                        },
                    ],
                },
                RecordDef {
                    name: "TextItem".into(),
                    fields: vec![
                        FieldDef {
                            name: "slug".into(),
                            ty: Type::Text,
                            doc: String::new(),
                            content: false,
                        },
                        FieldDef {
                            name: "active".into(),
                            ty: Type::Bool,
                            doc: String::new(),
                            content: false,
                        },
                    ],
                },
            ],
        };
        let int_field = StateField {
            name: "int_items".into(),
            ty: Type::list(Type::Record {
                name: "IntItem".into(),
            }),
            doc: String::new(),
            content: false,
            stream: false,
            keyed: Some("id".into()),
            per_session: false,
        };
        let text_field = StateField {
            name: "text_items".into(),
            ty: Type::list(Type::Record {
                name: "TextItem".into(),
            }),
            doc: String::new(),
            content: false,
            stream: false,
            keyed: Some("slug".into()),
            per_session: false,
        };

        let int_row = |id: i64, label: &str, score: f64| {
            Value::Record(vec![
                Value::Int(id),
                Value::Text(label.into()),
                Value::Float(score),
            ])
        };
        let text_row = |slug: &str, active: bool| {
            Value::Record(vec![Value::Text(slug.into()), Value::Bool(active)])
        };

        let descriptor = ProtocolDescriptor {
            modules: Vec::new(),
            events: Vec::new(),
            descriptor_version: DESCRIPTOR_VERSION,
            namespace: "mirror_test".into(),
            version: 1,
            types: types.clone(),
            state: vec![int_field.clone(), text_field.clone()],
            commands: Vec::new(),
        };

        let initial_int = Value::List(
            (0..30)
                .map(|i| int_row(i, &format!("item-{i}"), 0.0))
                .collect(),
        );
        let initial_text = Value::List(
            (0..20)
                .map(|i| text_row(&format!("k-{i}"), i % 2 == 0))
                .collect(),
        );
        let mut mirror =
            build_keyed_mirrors(&descriptor, &[initial_int.clone(), initial_text.clone()]);
        assert_eq!(mirror.len(), 2);

        // 1. Edit one item, append one, and verify `-0.0` matches `+0.0`.
        let mut step1_int: Vec<Value> = (0..30)
            .map(|i| {
                if i == 5 {
                    int_row(i, "edited-5", 1.5)
                } else if i == 10 {
                    int_row(i, "item-10", -0.0)
                } else {
                    int_row(i, &format!("item-{i}"), 0.0)
                }
            })
            .collect();
        step1_int.push(int_row(30, "added-30", 2.0));
        let step1_int = Value::List(step1_int);
        assert_matches_reference(
            0,
            &mut mirror,
            Some(&initial_int),
            &step1_int,
            &int_field,
            &types,
        );

        // 2. Delete a slice and reorder two blocks.
        let mut step2_int = Vec::new();
        for i in 15..28 {
            step2_int.push(int_row(i, &format!("item-{i}"), 0.0));
        }
        for i in 0..5 {
            step2_int.push(int_row(i, &format!("item-{i}"), 0.0));
        }
        let step2_int = Value::List(step2_int);
        assert_matches_reference(
            0,
            &mut mirror,
            Some(&step1_int),
            &step2_int,
            &int_field,
            &types,
        );

        // 3. Clear to empty, then refill (must fall back cleanly to full mode and rebuild digest).
        let empty = Value::List(Vec::new());
        assert_matches_reference(0, &mut mirror, Some(&step2_int), &empty, &int_field, &types);
        assert!(!mirror.contains_key(&0));
        let refilled = Value::List(
            (0..10)
                .map(|i| int_row(i, &format!("fresh-{i}"), 3.0))
                .collect(),
        );
        assert_matches_reference(0, &mut mirror, Some(&empty), &refilled, &int_field, &types);
        assert!(mirror.contains_key(&0));

        // 4. Duplicate key in next -> still matches reference for this step, and invalidates
        //    stored digest so the following step falls back to full encoding just like codec.rs.
        let with_dup = Value::List(vec![
            int_row(0, "fresh-0", 3.0),
            int_row(1, "fresh-1", 3.0),
            int_row(1, "fresh-1", 3.0),
            int_row(2, "fresh-2", 3.0),
        ]);
        assert_matches_reference(
            0,
            &mut mirror,
            Some(&refilled),
            &with_dup,
            &int_field,
            &types,
        );
        assert!(!mirror.contains_key(&0));
        let after_dup = Value::List(vec![int_row(0, "fresh-0", 3.0), int_row(2, "fresh-2", 3.0)]);
        assert_matches_reference(
            0,
            &mut mirror,
            Some(&with_dup),
            &after_dup,
            &int_field,
            &types,
        );

        // 5. Text-keyed list: insert, edit, delete, reorder.
        let mut step1_text: Vec<Value> = (0..20)
            .filter(|i| *i != 3 && *i != 14)
            .map(|i| text_row(&format!("k-{i}"), if i == 7 { false } else { i % 2 == 0 }))
            .collect();
        step1_text.insert(0, text_row("k-new", true));
        let step1_text = Value::List(step1_text);
        assert_matches_reference(
            1,
            &mut mirror,
            Some(&initial_text),
            &step1_text,
            &text_field,
            &types,
        );
    }

    #[test]
    fn non_keyed_fields_store_zero_entries_in_mirror() {
        let types = TypeTable {
            enums: vec![],
            records: vec![RecordDef {
                name: "Row".into(),
                fields: vec![
                    FieldDef {
                        name: "id".into(),
                        ty: Type::Int,
                        doc: String::new(),
                        content: false,
                    },
                    FieldDef {
                        name: "title".into(),
                        ty: Type::Text,
                        doc: String::new(),
                        content: true,
                    },
                ],
            }],
        };
        let descriptor = ProtocolDescriptor {
            modules: Vec::new(),
            events: Vec::new(),
            descriptor_version: DESCRIPTOR_VERSION,
            namespace: "compact".into(),
            version: 1,
            types: types.clone(),
            state: vec![
                StateField {
                    name: "large_blob".into(),
                    ty: Type::Text,
                    doc: String::new(),
                    content: false,
                    stream: false,
                    keyed: None,
                    per_session: false,
                },
                StateField {
                    name: "plain_list".into(),
                    ty: Type::list(Type::Text),
                    doc: String::new(),
                    content: false,
                    stream: false,
                    keyed: None,
                    per_session: false,
                },
                StateField {
                    name: "keyed_rows".into(),
                    ty: Type::list(Type::Record { name: "Row".into() }),
                    doc: String::new(),
                    content: false,
                    stream: false,
                    keyed: Some("id".into()),
                    per_session: false,
                },
            ],
            commands: Vec::new(),
        };
        let initial = vec![
            Value::Text("x".repeat(4096)),
            Value::List(
                (0..100)
                    .map(|i| Value::Text(format!("plain-{i}")))
                    .collect(),
            ),
            Value::List(vec![Value::Record(vec![
                Value::Int(1),
                Value::Text("one".into()),
            ])]),
        ];
        let mut mirror = build_keyed_mirrors(&descriptor, &initial);
        assert_eq!(mirror.keys().copied().collect::<Vec<_>>(), vec![2]);

        // Updating non-keyed fields must leave `mirror` untouched.
        let mut writer = Writer::new();
        encode_state_field_mirrored(
            0,
            Some(&mut mirror),
            &Value::Text("y".repeat(4096)),
            &descriptor.state[0],
            &types,
            &mut writer,
        );
        encode_state_field_mirrored(
            1,
            Some(&mut mirror),
            &Value::List(vec![Value::Text("only-one".into())]),
            &descriptor.state[1],
            &types,
            &mut writer,
        );
        assert_eq!(mirror.keys().copied().collect::<Vec<_>>(), vec![2]);
    }
}
