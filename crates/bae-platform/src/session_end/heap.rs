//! Memory for what is still to be done once a library has crashed ([`super::faults`]).
//!
//! It is often the heap that a library has broken. The C library ends the process where it notices
//! that, with the heap locked, and whoever takes or gives back anything then waits for ever or
//! crashes as well: nothing could be saved any more. From the crash on, Rust's code leaves that heap
//! alone. It takes new memory from the system. What it had stays where it is.

use std::alloc::{GlobalAlloc, Layout, System};
use std::ptr::{NonNull, null_mut};
use std::sync::atomic::{AtomicPtr, AtomicUsize, Ordering};

/// Addresses, of which only what is used takes memory. None is used twice.
const ROOM: usize = 1 << 36;
/// What is as large as this is given back all the same: a preview may go on meanwhile.
const LARGE: usize = 1 << 16;
const PAGE: usize = 1 << 12;
/// Where the C library's memory begins, however little is asked for: at a multiple of this. There is
/// code that counts on it, such as what reads numbers out of bytes, and ends the program where it
/// is not so.
const ALIGNED: usize = 16;

/// Where the new memory begins (null: no library has crashed).
static BEGINS: AtomicPtr<u8> = AtomicPtr::new(null_mut());
static TAKEN: AtomicUsize = AtomicUsize::new(0);

/// The program's heap: the C library's, as long as no library has crashed.
pub struct Heap;

/// From now on the C library's heap is left alone. (Called in the handler of a signal: this only
/// asks the system. Where it has no such room to give, all stays as it was.)
pub(super) fn leave() {
    BEGINS.store(room(), Ordering::Release);
}

/// Null: there is none.
fn room() -> *mut u8 {
    let kind = libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_NORESERVE;
    let access = libc::PROT_READ | libc::PROT_WRITE;
    // SAFETY: new memory, wherever there is room for it.
    unsafe {
        let begins = libc::mmap(null_mut(), ROOM, access, kind, -1, 0);
        if begins == libc::MAP_FAILED {
            return null_mut();
        }
        // (The system's own report of the crash would take all of it, used or not, and be too large
        // to be read.)
        libc::madvise(begins, ROOM, libc::MADV_DONTDUMP);
        begins.cast()
    }
}

fn new_memory() -> Option<NonNull<u8>> {
    NonNull::new(BEGINS.load(Ordering::Acquire))
}

/// (It is all zeros.)
fn take(begins: NonNull<u8>, layout: Layout) -> *mut u8 {
    let first = begins.addr().get();
    let place = |taken: usize| {
        let align = layout.align().max(ALIGNED);
        let from = (first + taken).checked_next_multiple_of(align)? - first;
        let to = from.checked_add(layout.size())?;
        (to <= ROOM).then_some((from, to))
    };
    let goes_on = |taken| place(taken).map(|(_, to)| to);
    let taken = TAKEN.try_update(Ordering::Relaxed, Ordering::Relaxed, goes_on);
    match taken.ok().and_then(place) {
        // SAFETY: within the new memory.
        Some((from, _)) => unsafe { begins.as_ptr().add(from) },
        None => null_mut(),
    }
}

fn give_back(begins: NonNull<u8>, at: *mut u8, layout: Layout) {
    let first = begins.addr().get();
    if layout.size() < LARGE || !(first..first + ROOM).contains(&at.addr()) {
        return;
    }
    let whole_pages = at.addr().next_multiple_of(PAGE)..(at.addr() + layout.size()) / PAGE * PAGE;
    // SAFETY: pages of the new memory that nobody uses any more.
    unsafe {
        let from = at.add(whole_pages.start - at.addr()).cast();
        libc::madvise(from, whole_pages.len(), libc::MADV_DONTNEED);
    }
}

// SAFETY: the system's allocator, or memory that is given out once.
unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        match new_memory() {
            // SAFETY: passed on as it came.
            None => unsafe { System.alloc(layout) },
            Some(begins) => take(begins, layout),
        }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        match new_memory() {
            // SAFETY: passed on as it came.
            None => unsafe { System.alloc_zeroed(layout) },
            Some(begins) => take(begins, layout),
        }
    }

    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        match new_memory() {
            // SAFETY: passed on as it came.
            None => unsafe { System.dealloc(at, layout) },
            Some(begins) => give_back(begins, at, layout),
        }
    }

    unsafe fn realloc(&self, at: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let Some(begins) = new_memory() else {
            // SAFETY: passed on as it came.
            return unsafe { System.realloc(at, layout, size) };
        };
        // SAFETY: the caller has seen to it that this is a layout. Both are there for as much.
        unsafe {
            let new = take(
                begins,
                Layout::from_size_align_unchecked(size, layout.align()),
            );
            if !new.is_null() {
                new.copy_from_nonoverlapping(at, layout.size().min(size));
                give_back(begins, at, layout);
            }
            new
        }
    }
}

/// For the tests of this crate, as the program has it.
#[cfg(test)]
#[global_allocator]
static HEAP: Heap = Heap;

#[cfg(test)]
mod tests {
    use super::*;

    /// (Of this process's own heap nothing changes: only what the program calls is new.)
    #[test]
    fn new_memory_is_given_out_once() {
        let begins = NonNull::new(room()).unwrap();
        let mut last = begins.addr().get();
        let pieces = [(1, 1), (3, 1), (24, 8), (100, 16), (3 * LARGE, 64)];
        for (size, align) in pieces.into_iter().chain([(5, 1 << 21)]) {
            let layout = Layout::from_size_align(size, align).unwrap();
            let at = take(begins, layout);
            assert!(at.addr() >= last && at.addr().is_multiple_of(align.max(ALIGNED)));
            // SAFETY: it was just taken.
            unsafe {
                assert_eq!(at.add(size - 1).read(), 0);
                at.write_bytes(7, size);
                give_back(begins, at, layout);
                // (What is small stays, and what is large is empty again.)
                assert_eq!(at.add(size / 2).read(), if size < LARGE { 7 } else { 0 });
            }
            last = at.addr() + size;
        }
        let more = Layout::from_size_align(ROOM, 1).unwrap();
        assert!(take(begins, more).is_null());
        // SAFETY: nobody uses it any more.
        unsafe { libc::munmap(begins.as_ptr().cast(), ROOM) };
    }
}
