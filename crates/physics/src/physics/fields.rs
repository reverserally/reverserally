//! Read-only field spans. Large world buffers stay borrowed until encoded.
pub enum Data<'a> {
    Borrowed(&'a [u8]),
    Owned(Vec<u8>),
    PagedU16(&'a super::paged::Paged<u16>),
    PagedBytes(&'a super::paged::Paged<u8>),
}

impl Data<'_> {
    pub fn len(&self) -> usize {
        match self {
            Self::Borrowed(v) => v.len(),
            Self::Owned(v) => v.len(),
            Self::PagedU16(v) => v.len() * 2,
            Self::PagedBytes(v) => v.len(),
        }
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn matches(&self, bytes: &[u8]) -> bool {
        self.len() == bytes.len()
            && match self {
                Self::Borrowed(v) => *v == bytes,
                Self::Owned(v) => v == bytes,
                Self::PagedBytes(v) => v
                    .pages()
                    .iter()
                    .zip(bytes.chunks(super::paged::PAGE))
                    .all(|(page, bytes)| page.as_slice() == bytes),
                Self::PagedU16(v) => v
                    .iter()
                    .zip(bytes.as_chunks::<2>().0)
                    .all(|(a, b)| a.to_le_bytes() == *b),
            }
    }
    pub fn append_to(&self, out: &mut Vec<u8>) {
        match self {
            Self::Borrowed(v) => out.extend_from_slice(v),
            Self::Owned(v) => out.extend_from_slice(v),
            Self::PagedBytes(v) => {
                for page in v.pages() {
                    out.extend_from_slice(page);
                }
            }
            Self::PagedU16(v) => {
                for n in v.iter() {
                    out.extend_from_slice(&n.to_le_bytes());
                }
            }
        }
    }
    /// Byte equality without materializing paged buffers; pages still shared by
    /// copy-on-write clones compare by pointer.
    pub fn same(&self, other: &Data<'_>) -> bool {
        match (self, other) {
            (Self::PagedBytes(a), Data::PagedBytes(b)) => a == b,
            (Self::PagedU16(a), Data::PagedU16(b)) => a == b,
            (Self::Borrowed(a), Data::Borrowed(b)) => a == b,
            (Self::Owned(a), Data::Owned(b)) => a == b,
            (a, b) => {
                let mut bytes = Vec::with_capacity(b.len());
                b.append_to(&mut bytes);
                a.matches(&bytes)
            }
        }
    }
    pub fn into_owned(self) -> Vec<u8> {
        match self {
            Self::Owned(v) => v,
            data => {
                let mut out = Vec::with_capacity(data.len());
                data.append_to(&mut out);
                out
            }
        }
    }
}

pub struct View<'a> {
    pub path: String,
    pub layout: String,
    pub data: Data<'a>,
}
