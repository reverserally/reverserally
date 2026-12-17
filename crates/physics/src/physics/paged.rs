//! Copy-on-write raster pages. A transaction copies only pages it writes.
use std::{
    ops::{Deref, Index, IndexMut},
    sync::{Arc, OnceLock},
};

pub const PAGE: usize = 4096;

#[derive(Clone, Debug)]
pub struct Paged<T, const N: usize = PAGE> {
    // Two-level COW: cloning a World for GR2 AI forecasts bumps one Arc
    // instead of cloning the page table Vec and bumping every page Arc.
    pages: Arc<Vec<Arc<Vec<T>>>>,
    len: usize,
    // Contiguous diagnostic/export consumers are uncommon. Physics, audio and
    // recording use indexing/iterators/pages and never populate this cache.
    flat: OnceLock<Arc<Vec<T>>>,
}
impl<T: Clone, const N: usize> From<Vec<T>> for Paged<T, N> {
    fn from(values: Vec<T>) -> Self {
        Self {
            pages: Arc::new(values.chunks(N).map(|v| Arc::new(v.to_vec())).collect()),
            len: values.len(),
            flat: OnceLock::new(),
        }
    }
}
impl<T, const N: usize> Default for Paged<T, N> {
    fn default() -> Self {
        Self {
            pages: Arc::new(Vec::new()),
            len: 0,
            flat: OnceLock::new(),
        }
    }
}
impl<T, const N: usize> Paged<T, N> {
    pub fn len(&self) -> usize {
        self.len
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.pages.iter().flat_map(|p| p.iter())
    }
    pub(crate) fn pages(&self) -> &[Arc<Vec<T>>] {
        &self.pages
    }
    /// Whether page `index` is the same allocation in both. Copy-on-write
    /// means a shared page also has identical contents.
    pub(crate) fn same_page(&self, other: &Self, index: usize) -> bool {
        match (self.pages.get(index), other.pages.get(index)) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
    /// Pages that are not the same allocation as `previous`'s, each with its
    /// first element's index. Copy-on-write means every other page is equal.
    pub fn unshared_pages<'a>(
        &'a self,
        previous: &'a Self,
    ) -> impl Iterator<Item = (usize, &'a [T])> + 'a {
        self.pages
            .iter()
            .enumerate()
            .filter(|(i, page)| {
                previous
                    .pages
                    .get(*i)
                    .is_none_or(|other| !Arc::ptr_eq(page, other))
            })
            .map(|(i, page)| (i * N, page.as_slice()))
    }
    pub fn retained_bytes(&self) -> usize {
        self.pages.capacity() * std::mem::size_of::<Arc<Vec<T>>>()
            + self
                .pages
                .iter()
                .map(|p| {
                    p.capacity() * std::mem::size_of::<T>()
                        + std::mem::size_of::<Vec<T>>()
                        + 2 * std::mem::size_of::<usize>()
                })
                .sum::<usize>()
            + self.flat.get().map_or(0, |v| {
                v.capacity() * std::mem::size_of::<T>()
                    + std::mem::size_of::<Vec<T>>()
                    + 2 * std::mem::size_of::<usize>()
            })
    }
}
impl<T: Clone, const N: usize> Paged<T, N> {
    pub fn push(&mut self, value: T) {
        self.flat.take();
        let pages = Arc::make_mut(&mut self.pages);
        if self.len.is_multiple_of(N) {
            pages.push(Arc::new(Vec::new()));
        }
        Arc::make_mut(pages.last_mut().unwrap()).push(value);
        self.len += 1;
    }
    pub fn pop(&mut self) -> Option<T> {
        if self.len == 0 {
            return None;
        }
        self.flat.take();
        let pages = Arc::make_mut(&mut self.pages);
        let value = Arc::make_mut(pages.last_mut().unwrap()).pop();
        self.len -= 1;
        if self.len.is_multiple_of(N) {
            pages.pop();
        }
        value
    }
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.flat.take();
        Arc::make_mut(&mut self.pages)
            .iter_mut()
            .flat_map(|p| Arc::make_mut(p).iter_mut())
    }
    pub fn fill(&mut self, value: T) {
        self.iter_mut().for_each(|v| *v = value.clone());
    }
    /// Make page `index` the same allocation as `other`'s. The caller has
    /// checked that both pages hold the same values.
    pub(crate) fn share_page(&mut self, other: &Self, index: usize) {
        self.flat.take();
        Arc::make_mut(&mut self.pages)[index] = other.pages[index].clone();
    }
    /// Detach page `index` alone for writing; every other page stays shared.
    pub(crate) fn page_mut(&mut self, index: usize) -> &mut [T] {
        self.flat.take();
        let page: &mut Arc<Vec<T>> = &mut Arc::make_mut(&mut self.pages)[index];
        Arc::make_mut(page).as_mut_slice()
    }
    pub fn copy_from_slice(&mut self, values: &[T]) {
        assert_eq!(values.len(), self.len);
        for (page, values) in Arc::make_mut(&mut self.pages)
            .iter_mut()
            .zip(values.chunks(N))
        {
            Arc::make_mut(page).clone_from_slice(values);
        }
        self.flat.take();
    }
    pub fn as_slice(&self) -> &[T] {
        self.flat
            .get_or_init(|| Arc::new(self.iter().cloned().collect()))
            .as_slice()
    }
}
impl<T: Clone + PartialEq, const N: usize> Paged<T, N> {
    /// Restore a snapshot without detaching pages whose bytes already match.
    pub(crate) fn restore_slice(&mut self, values: &[T]) {
        assert_eq!(values.len(), self.len);
        for (i, values) in values.chunks(N).enumerate() {
            if self.pages[i].as_slice() != values {
                Arc::make_mut(&mut Arc::make_mut(&mut self.pages)[i]).clone_from_slice(values);
                self.flat.take();
            }
        }
    }
}
impl Paged<u16> {
    pub(crate) fn restore_le_bytes(&mut self, values: &[u8]) {
        assert_eq!(values.len(), self.len * 2);
        for (i, values) in values.chunks(PAGE * 2).enumerate() {
            let words = values.as_chunks::<2>().0;
            if self.pages[i]
                .iter()
                .zip(words)
                .any(|(a, b)| a.to_le_bytes() != *b)
            {
                for (to, from) in Arc::make_mut(&mut Arc::make_mut(&mut self.pages)[i])
                    .iter_mut()
                    .zip(words)
                {
                    *to = u16::from_le_bytes(*from);
                }
                self.flat.take();
            }
        }
    }
}
impl<T, const N: usize> Index<usize> for Paged<T, N> {
    type Output = T;
    fn index(&self, index: usize) -> &T {
        &self.pages[index / N][index % N]
    }
}
impl<T: Clone, const N: usize> IndexMut<usize> for Paged<T, N> {
    fn index_mut(&mut self, index: usize) -> &mut T {
        self.flat.take();
        &mut Arc::make_mut(&mut Arc::make_mut(&mut self.pages)[index / N])[index % N]
    }
}
impl<T: Clone, const N: usize> Deref for Paged<T, N> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        self.as_slice()
    }
}
impl<T: PartialEq, const N: usize> PartialEq for Paged<T, N> {
    fn eq(&self, other: &Self) -> bool {
        self.len == other.len
            && (Arc::ptr_eq(&self.pages, &other.pages)
                || self
                    .pages
                    .iter()
                    .zip(other.pages.iter())
                    .all(|(a, b)| Arc::ptr_eq(a, b) || a == b))
    }
}
impl<T: Eq, const N: usize> Eq for Paged<T, N> {}
impl<T: serde::Serialize, const N: usize> serde::Serialize for Paged<T, N> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.iter())
    }
}
impl<T: Clone, const N: usize> FromIterator<T> for Paged<T, N> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        Vec::from_iter(iter).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn small_record_pages_share_untouched_data_and_isolate_growth() {
        let a: Paged<u32, 64> = (0..129).collect();
        let mut b = a.clone();
        b[64] = 999;
        assert!(Arc::ptr_eq(&a.pages[0], &b.pages[0]));
        assert!(!Arc::ptr_eq(&a.pages[1], &b.pages[1]));
        assert!(Arc::ptr_eq(&a.pages[2], &b.pages[2]));
        assert_eq!(a[64], 64);
        assert_eq!(b.pop(), Some(128));
        assert_eq!(b.len(), 128);
        b.push(7);
        assert_eq!(b[128], 7);
        assert_eq!(a[128], 128);
        assert_eq!(b.as_slice()[64], 999);
    }
    #[test]
    fn writes_isolate_only_touched_pages_and_invalidate_flat_views() {
        let a: Paged<u8> = vec![3; PAGE * 2 + 1].into();
        assert_eq!(a.as_slice()[PAGE], 3);
        let mut b = a.clone();
        b[PAGE] = 9;
        assert_eq!(a[PAGE], 3);
        assert_eq!(b.as_slice()[PAGE], 9);
        assert!(Arc::ptr_eq(&a.pages[0], &b.pages[0]));
        assert!(!Arc::ptr_eq(&a.pages[1], &b.pages[1]));
        assert!(Arc::ptr_eq(&a.pages[2], &b.pages[2]));
        b.copy_from_slice(&vec![7; a.len()]);
        assert_eq!(b.as_slice(), vec![7; a.len()]);
        assert_eq!(a.iter().copied().collect::<Vec<_>>(), vec![3; a.len()]);
        b.fill(5);
        assert!(b.iter().all(|v| *v == 5));
    }
}
