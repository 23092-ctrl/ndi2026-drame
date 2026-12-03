//! Allocateur par pointeur croissant sur des blocs `mmap`.
//!
//! Chaque requête vit dans un processus fils éphémère : sa mémoire est rendue d'un
//! coup au système à sa fin, inutile de gérer une liste de blocs libres. Seul le
//! dernier bloc alloué est libéré ou agrandi sur place (cas des `String` et `Vec`
//! qui grandissent pendant le rendu).

use crate::sys;
use core::alloc::{GlobalAlloc, Layout};
use core::cell::Cell;
use core::ptr::null_mut;

const CHUNK: usize = 64 * 1024;

pub struct Bump {
    next: Cell<usize>,
    end: Cell<usize>,
}

// SAFETY : un seul thread par processus.
unsafe impl Sync for Bump {}

impl Bump {
    pub const fn new() -> Self {
        Self {
            next: Cell::new(0),
            end: Cell::new(0),
        }
    }
}

unsafe impl GlobalAlloc for Bump {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let mut start = (self.next.get() + l.align() - 1) & !(l.align() - 1);
        if self.next.get() == 0 || start + l.size() > self.end.get() {
            let len = (l.size() + l.align()).max(CHUNK).next_multiple_of(4096);
            let Some(p) = sys::mmap(len, false) else {
                return null_mut();
            };
            self.end.set(p as usize + len);
            start = (p as usize + l.align() - 1) & !(l.align() - 1);
        }
        self.next.set(start + l.size());
        start as *mut u8
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        if p as usize + l.size() == self.next.get() {
            self.next.set(p as usize);
        }
    }

    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        let top = p as usize + l.size() == self.next.get();
        if top && p as usize + size <= self.end.get() {
            self.next.set(p as usize + size);
            return p;
        }
        let new = self.alloc(Layout::from_size_align_unchecked(size, l.align()));
        if !new.is_null() {
            core::ptr::copy_nonoverlapping(p, new, l.size().min(size));
            self.dealloc(p, l);
        }
        new
    }
}
