//! Port of `src/world/nbt.zig`: the NBT (Named Binary Tag) format used by
//! chunk saves and entity data.
//!
//! The Zig original stores strings as raw bytes and keeps compound entries in
//! insertion order; this port keeps raw bytes and uses a `BTreeMap`, which
//! preserves NBT's unordered-map semantics with deterministic output.

use std::collections::BTreeMap;
use std::io::{self, Read, Write};

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagId {
    End = 0,
    Byte = 1,
    Short = 2,
    Int = 3,
    Long = 4,
    Float = 5,
    Double = 6,
    ByteArray = 7,
    String = 8,
    List = 9,
    Compound = 10,
}

impl TagId {
    pub fn from_u8(value: u8) -> io::Result<TagId> {
        Ok(match value {
            0 => TagId::End,
            1 => TagId::Byte,
            2 => TagId::Short,
            3 => TagId::Int,
            4 => TagId::Long,
            5 => TagId::Float,
            6 => TagId::Double,
            7 => TagId::ByteArray,
            8 => TagId::String,
            9 => TagId::List,
            10 => TagId::Compound,
            other => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("unknown NBT tag id {other}"),
                ));
            }
        })
    }

    pub fn to_u8(self) -> u8 {
        self as u8
    }
}

pub type Compound = BTreeMap<Vec<u8>, Tag>;

#[derive(Clone, Debug, PartialEq)]
pub struct List {
    pub element_type: TagId,
    pub items: Vec<Tag>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Tag {
    End,
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(Vec<u8>),
    String(Vec<u8>),
    List(List),
    Compound(Compound),
}

impl Tag {
    pub fn id(&self) -> TagId {
        match self {
            Tag::End => TagId::End,
            Tag::Byte(_) => TagId::Byte,
            Tag::Short(_) => TagId::Short,
            Tag::Int(_) => TagId::Int,
            Tag::Long(_) => TagId::Long,
            Tag::Float(_) => TagId::Float,
            Tag::Double(_) => TagId::Double,
            Tag::ByteArray(_) => TagId::ByteArray,
            Tag::String(_) => TagId::String,
            Tag::List(_) => TagId::List,
            Tag::Compound(_) => TagId::Compound,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct NamedTag {
    pub name: Vec<u8>,
    pub tag: Tag,
}

/// Inserts a tag under a copied key.
pub fn put_duped(compound: &mut Compound, key: &[u8], tag: Tag) {
    compound.insert(key.to_vec(), tag);
}

pub fn int_field(compound: &Compound, key: &[u8]) -> Option<i32> {
    match compound.get(key)? {
        Tag::Int(value) => Some(*value),
        _ => None,
    }
}

pub fn short_field(compound: &Compound, key: &[u8]) -> i16 {
    match compound.get(key) {
        Some(Tag::Short(value)) => *value,
        _ => 0,
    }
}

fn write_string<W: Write>(w: &mut W, s: &[u8]) -> io::Result<()> {
    let len = u16::try_from(s.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "NBT string too long"))?;
    w.write_all(&len.to_be_bytes())?;
    w.write_all(s)
}

fn write_payload<W: Write>(w: &mut W, tag: &Tag) -> io::Result<()> {
    match tag {
        Tag::End => {}
        Tag::Byte(v) => w.write_all(&v.to_be_bytes())?,
        Tag::Short(v) => w.write_all(&v.to_be_bytes())?,
        Tag::Int(v) => w.write_all(&v.to_be_bytes())?,
        Tag::Long(v) => w.write_all(&v.to_be_bytes())?,
        Tag::Float(v) => w.write_all(&v.to_bits().to_be_bytes())?,
        Tag::Double(v) => w.write_all(&v.to_bits().to_be_bytes())?,
        Tag::ByteArray(v) => {
            let len = i32::try_from(v.len())
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "byte array too long"))?;
            w.write_all(&len.to_be_bytes())?;
            w.write_all(v)?;
        }
        Tag::String(v) => write_string(w, v)?,
        Tag::List(l) => {
            w.write_all(&[l.element_type.to_u8()])?;
            let count = i32::try_from(l.items.len())
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "list too long"))?;
            w.write_all(&count.to_be_bytes())?;
            for item in &l.items {
                write_payload(w, item)?;
            }
        }
        Tag::Compound(c) => {
            for (key, value) in c {
                w.write_all(&[value.id().to_u8()])?;
                write_string(w, key)?;
                write_payload(w, value)?;
            }
            w.write_all(&[0])?;
        }
    }
    Ok(())
}

pub fn write_named<W: Write>(w: &mut W, name: &[u8], tag: &Tag) -> io::Result<()> {
    w.write_all(&[tag.id().to_u8()])?;
    write_string(w, name)?;
    write_payload(w, tag)
}

fn read_string<R: Read>(r: &mut R) -> io::Result<Vec<u8>> {
    let mut len = [0u8; 2];
    r.read_exact(&mut len)?;
    let len = u16::from_be_bytes(len) as usize;
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf)?;
    Ok(buf)
}

fn read_payload<R: Read>(r: &mut R, id: TagId) -> io::Result<Tag> {
    Ok(match id {
        TagId::End => Tag::End,
        TagId::Byte => {
            let mut b = [0u8; 1];
            r.read_exact(&mut b)?;
            Tag::Byte(b[0] as i8)
        }
        TagId::Short => {
            let mut b = [0u8; 2];
            r.read_exact(&mut b)?;
            Tag::Short(i16::from_be_bytes(b))
        }
        TagId::Int => {
            let mut b = [0u8; 4];
            r.read_exact(&mut b)?;
            Tag::Int(i32::from_be_bytes(b))
        }
        TagId::Long => {
            let mut b = [0u8; 8];
            r.read_exact(&mut b)?;
            Tag::Long(i64::from_be_bytes(b))
        }
        TagId::Float => {
            let mut b = [0u8; 4];
            r.read_exact(&mut b)?;
            Tag::Float(f32::from_bits(u32::from_be_bytes(b)))
        }
        TagId::Double => {
            let mut b = [0u8; 8];
            r.read_exact(&mut b)?;
            Tag::Double(f64::from_bits(u64::from_be_bytes(b)))
        }
        TagId::ByteArray => {
            let mut b = [0u8; 4];
            r.read_exact(&mut b)?;
            let len = i32::from_be_bytes(b);
            let len = usize::try_from(len).map_err(|_| {
                io::Error::new(io::ErrorKind::InvalidData, "negative byte array length")
            })?;
            let mut buf = vec![0u8; len];
            r.read_exact(&mut buf)?;
            Tag::ByteArray(buf)
        }
        TagId::String => Tag::String(read_string(r)?),
        TagId::List => {
            let mut type_byte = [0u8; 1];
            r.read_exact(&mut type_byte)?;
            let element_type = TagId::from_u8(type_byte[0])?;
            let mut b = [0u8; 4];
            r.read_exact(&mut b)?;
            let count = i32::from_be_bytes(b);
            let count = usize::try_from(count)
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "negative list length"))?;
            let mut items = Vec::with_capacity(count.min(1024));
            for _ in 0..count {
                items.push(read_payload(r, element_type)?);
            }
            Tag::List(List {
                element_type,
                items,
            })
        }
        TagId::Compound => {
            let mut map = Compound::new();
            loop {
                let mut type_byte = [0u8; 1];
                r.read_exact(&mut type_byte)?;
                if type_byte[0] == 0 {
                    break;
                }
                let child_id = TagId::from_u8(type_byte[0])?;
                let name = read_string(r)?;
                let value = read_payload(r, child_id)?;
                map.insert(name, value);
            }
            Tag::Compound(map)
        }
    })
}

pub fn read_named<R: Read>(r: &mut R) -> io::Result<NamedTag> {
    let mut type_byte = [0u8; 1];
    r.read_exact(&mut type_byte)?;
    let id = TagId::from_u8(type_byte[0])?;
    let name = read_string(r)?;
    let tag = read_payload(r, id)?;
    Ok(NamedTag { name, tag })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_a_compound_with_every_tag_type_including_a_nested_list_and_compound() {
        let mut inner = Compound::new();
        inner.insert(b"greeting".to_vec(), Tag::String(b"hello".to_vec()));

        let list_items = vec![Tag::Int(1), Tag::Int(2), Tag::Int(3)];

        let mut root = Compound::new();
        root.insert(b"a_byte".to_vec(), Tag::Byte(-12));
        root.insert(b"a_short".to_vec(), Tag::Short(-1234));
        root.insert(b"an_int".to_vec(), Tag::Int(-123456));
        root.insert(b"a_long".to_vec(), Tag::Long(-123456789));
        root.insert(b"a_float".to_vec(), Tag::Float(1.5));
        root.insert(b"a_double".to_vec(), Tag::Double(2.5));
        root.insert(b"bytes".to_vec(), Tag::ByteArray(vec![1, 2, 3]));
        root.insert(b"a_string".to_vec(), Tag::String(b"world".to_vec()));
        root.insert(
            b"a_list".to_vec(),
            Tag::List(List {
                element_type: TagId::Int,
                items: list_items,
            }),
        );
        root.insert(b"a_compound".to_vec(), Tag::Compound(inner));

        let root_tag = Tag::Compound(root);

        let mut bytes = Vec::new();
        write_named(&mut bytes, b"root", &root_tag).unwrap();

        let mut reader = io::Cursor::new(&bytes);
        let parsed = read_named(&mut reader).unwrap();

        assert_eq!(parsed.name, b"root".to_vec());
        let Tag::Compound(parsed_compound) = &parsed.tag else {
            panic!("expected compound");
        };
        assert_eq!(parsed_compound.get(b"a_byte".as_slice()), Some(&Tag::Byte(-12)));
        assert_eq!(parsed_compound.get(b"a_short".as_slice()), Some(&Tag::Short(-1234)));
        assert_eq!(parsed_compound.get(b"an_int".as_slice()), Some(&Tag::Int(-123456)));
        assert_eq!(parsed_compound.get(b"a_long".as_slice()), Some(&Tag::Long(-123456789)));
        assert_eq!(parsed_compound.get(b"a_float".as_slice()), Some(&Tag::Float(1.5)));
        assert_eq!(parsed_compound.get(b"a_double".as_slice()), Some(&Tag::Double(2.5)));
        assert_eq!(
            parsed_compound.get(b"bytes".as_slice()),
            Some(&Tag::ByteArray(vec![1, 2, 3]))
        );
        assert_eq!(
            parsed_compound.get(b"a_string".as_slice()),
            Some(&Tag::String(b"world".to_vec()))
        );

        let Some(Tag::List(parsed_list)) = parsed_compound.get(b"a_list".as_slice()) else {
            panic!("expected list");
        };
        assert_eq!(TagId::Int, parsed_list.element_type);
        assert_eq!(3, parsed_list.items.len());
        assert_eq!(Tag::Int(2), parsed_list.items[1]);

        let Some(Tag::Compound(parsed_inner)) = parsed_compound.get(b"a_compound".as_slice())
        else {
            panic!("expected compound");
        };
        assert_eq!(
            parsed_inner.get(b"greeting".as_slice()),
            Some(&Tag::String(b"hello".to_vec()))
        );
    }

    #[test]
    fn an_empty_compound_round_trips_to_just_a_tag_end_terminator() {
        let root_tag = Tag::Compound(Compound::new());

        let mut bytes = Vec::new();
        write_named(&mut bytes, b"", &root_tag).unwrap();

        assert_eq!(bytes, vec![10, 0, 0, 0]);
    }

    #[test]
    fn field_helpers_read_typed_values_and_default_missing_ones() {
        let mut compound = Compound::new();
        compound.insert(b"count".to_vec(), Tag::Int(42));
        compound.insert(b"name".to_vec(), Tag::String(b"x".to_vec()));
        compound.insert(b"level".to_vec(), Tag::Short(7));

        assert_eq!(int_field(&compound, b"count"), Some(42));
        assert_eq!(int_field(&compound, b"name"), None);
        assert_eq!(int_field(&compound, b"missing"), None);
        assert_eq!(short_field(&compound, b"level"), 7);
        assert_eq!(short_field(&compound, b"missing"), 0);

        put_duped(&mut compound, b"fresh", Tag::Int(1));
        assert_eq!(int_field(&compound, b"fresh"), Some(1));
    }

    #[test]
    fn an_unknown_tag_id_is_an_invalid_data_error() {
        let bytes = [99u8];
        let mut reader = io::Cursor::new(&bytes);
        let err = read_named(&mut reader).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    }
}
