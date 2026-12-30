//! The bytes of a string value.
//!
//! [`Bytes`] is a counted reference like `Rc<[u8]>`, with one addition: a
//! text built piece by piece (`c := c + x`) keeps free room at its end, and
//! the next piece is written there instead of copying the whole text. The
//! strings that share the buffer do not notice, each of them knows its own
//! length and the bytes within it never change.

use std::alloc::{alloc, dealloc, handle_alloc_error, Layout};
use std::cell::Cell;
use std::marker::PhantomData;
use std::ops::Deref;
use std::ptr::NonNull;

/// The start of the allocation; `capacity` bytes of text follow it.
struct Header {
    /// Number of [`Bytes`] that share the buffer.
    count: Cell<usize>,
    /// Bytes written so far. A string as long as this may be continued in
    /// place.
    used: Cell<usize>,
    capacity: usize,
    /// The text is the result of a concatenation; one more piece is likely
    /// to follow.
    joined: bool,
}

const HEADER: usize = std::mem::size_of::<Header>();

/// A result shorter than this gets no free room.
const MIN_ROOM: usize = 128;

pub struct Bytes {
    /// `None` for the empty string.
    buffer: Option<NonNull<Header>>,
    len: usize,
    /// Neither `Send` nor `Sync`: the count is not atomic.
    marker: PhantomData<*const Header>,
}

fn layout(capacity: usize) -> Layout {
    let size = HEADER.checked_add(capacity).expect("string size");
    Layout::from_size_align(size, std::mem::align_of::<Header>()).expect("string size")
}

/// # Safety
/// `buffer` must come from [`Bytes::allocate`] and still be allocated.
unsafe fn data(buffer: NonNull<Header>) -> *mut u8 {
    // SAFETY: the text follows the header in the same allocation.
    unsafe { buffer.as_ptr().cast::<u8>().add(HEADER) }
}

impl Bytes {
    pub const fn new() -> Bytes {
        Bytes {
            buffer: None,
            len: 0,
            marker: PhantomData,
        }
    }

    /// A new buffer with the text `first` + `second`.
    fn allocate(first: &[u8], second: &[u8], capacity: usize, joined: bool) -> Bytes {
        let len = first.len() + second.len();
        if len == 0 {
            return Bytes::new();
        }
        let capacity = capacity.max(len);
        let layout = layout(capacity);
        // SAFETY: the layout has the size of the header at least; the header
        // is written before it is used and both parts fit in the capacity.
        let buffer = unsafe {
            let Some(buffer) = NonNull::new(alloc(layout).cast::<Header>()) else {
                handle_alloc_error(layout)
            };
            buffer.as_ptr().write(Header {
                count: Cell::new(1),
                used: Cell::new(len),
                capacity,
                joined,
            });
            let text = data(buffer);
            std::ptr::copy_nonoverlapping(first.as_ptr(), text, first.len());
            std::ptr::copy_nonoverlapping(second.as_ptr(), text.add(first.len()), second.len());
            buffer
        };
        Bytes {
            buffer: Some(buffer),
            len,
            marker: PhantomData,
        }
    }

    fn header(&self) -> Option<&Header> {
        // SAFETY: the buffer lives while a string refers to it; the header
        // changes only through its cells.
        self.buffer.map(|buffer| unsafe { &*buffer.as_ptr() })
    }

    /// The text followed by `other`.
    pub fn join(&self, other: &Bytes) -> Bytes {
        let (Some(buffer), Some(header)) = (self.buffer, self.header()) else {
            return Bytes::allocate(other, &[], 0, true);
        };
        let len = self.len + other.len;
        if header.used.get() == self.len && len <= header.capacity {
            // SAFETY: the room from `used` to `capacity` belongs to no
            // string, so nothing refers to it and it cannot overlap `other`.
            unsafe {
                let end = data(buffer).add(self.len);
                std::ptr::copy_nonoverlapping(other.as_ptr(), end, other.len);
            }
            header.used.set(len);
            let mut result = self.clone();
            result.len = len;
            return result;
        }
        let room = if header.joined && len >= MIN_ROOM { len } else { 0 };
        Bytes::allocate(self, other, len + room, true)
    }

    /// Whether another string uses the same buffer.
    pub fn is_shared(&self) -> bool {
        self.header().is_some_and(|header| header.count.get() > 1)
    }

    /// Whether both are the same string in memory.
    pub fn same(&self, other: &Bytes) -> bool {
        self.buffer == other.buffer && self.len == other.len
    }
}

impl Deref for Bytes {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        match self.buffer {
            // SAFETY: the first `len` bytes are written and never change.
            Some(buffer) => unsafe { std::slice::from_raw_parts(data(buffer), self.len) },
            None => &[],
        }
    }
}

impl Clone for Bytes {
    fn clone(&self) -> Bytes {
        if let Some(header) = self.header() {
            header.count.set(header.count.get() + 1);
        }
        Bytes {
            buffer: self.buffer,
            len: self.len,
            marker: PhantomData,
        }
    }
}

impl Drop for Bytes {
    fn drop(&mut self) {
        let (Some(buffer), Some(header)) = (self.buffer, self.header()) else {
            return;
        };
        let count = header.count.get() - 1;
        header.count.set(count);
        if count == 0 {
            let layout = layout(header.capacity);
            // SAFETY: this was the last string of the buffer, allocated with
            // the same layout.
            unsafe { dealloc(buffer.as_ptr().cast(), layout) };
        }
    }
}

impl Default for Bytes {
    fn default() -> Bytes {
        Bytes::new()
    }
}

impl AsRef<[u8]> for Bytes {
    fn as_ref(&self) -> &[u8] {
        self
    }
}

impl From<&[u8]> for Bytes {
    fn from(text: &[u8]) -> Bytes {
        Bytes::allocate(text, &[], 0, false)
    }
}

impl From<Vec<u8>> for Bytes {
    fn from(text: Vec<u8>) -> Bytes {
        Bytes::from(&text[..])
    }
}

impl PartialEq for Bytes {
    fn eq(&self, other: &Bytes) -> bool {
        self[..] == other[..]
    }
}

impl Eq for Bytes {}

impl std::fmt::Debug for Bytes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self[..].fmt(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Bytes {
        Bytes::from(s.as_bytes())
    }

    #[test]
    fn pieces_keep_older_strings() {
        let mut all = vec![Bytes::new()];
        let mut model = Vec::new();
        for i in 0..2000u32 {
            let piece = i.to_string();
            model.extend_from_slice(piece.as_bytes());
            let next = all.last().expect("a string").join(&text(&piece));
            all.push(next);
        }
        for string in &all {
            assert_eq!(string[..], model[..string.len()]);
        }
        assert_eq!(all.last().expect("a string").len(), model.len());
    }

    #[test]
    fn two_continuations_of_one_string() {
        let mut base = text(&"a".repeat(MIN_ROOM));
        for _ in 0..3 {
            base = base.join(&text("b"));
        }
        let (one, two) = (base.join(&text("one")), base.join(&text("two")));
        assert!(one.ends_with(b"abbbone"));
        assert!(two.ends_with(b"abbbtwo"));
        assert!(base.ends_with(b"abbb"));
        drop(base);
        drop(one);
        assert_eq!(two.len(), MIN_ROOM + 6);
    }

    #[test]
    fn joins_itself_and_empty() {
        let mut c = text("xy");
        for _ in 0..10 {
            c = c.join(&c);
        }
        assert_eq!(c[..], *"xy".repeat(1024).as_bytes());
        assert_eq!(c.join(&Bytes::new()), c);
        assert_eq!(Bytes::new().join(&c), c);
        assert_eq!(Bytes::new().join(&Bytes::new())[..], []);
        assert!(c.same(&c.clone()));
        assert!(!c.same(&text("xy")));
    }
}
