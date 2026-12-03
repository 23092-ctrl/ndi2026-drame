//! Données partagées entre le parent et les processus fils : une zone `mmap`
//! partagée contenant le TSV, protégée par un verrou inter-processus.
//!
//! Le verrou contient le pid de son détenteur : si ce processus a disparu (arrêt
//! brutal pendant l'écriture), le suivant reprend le verrou au lieu d'attendre à jamais.

use crate::sys;
use core::sync::atomic::{AtomicU32, Ordering};

/// 1 Mo : environ 20 000 éléments ; seules les pages écrites occupent de la mémoire.
const SIZE: usize = 1 << 20;
const HEADER: usize = 8;

pub struct Shared {
    base: *mut u8,
}

pub struct Guard<'a> {
    shared: &'a Shared,
}

impl Shared {
    pub fn new(initial: &[u8]) -> Option<Self> {
        if initial.len() > SIZE - HEADER {
            return None;
        }
        let s = Self {
            base: sys::mmap(SIZE, true)?,
        };
        s.lock().append(initial);
        Some(s)
    }

    fn holder(&self) -> &AtomicU32 {
        // SAFETY : début de la zone, aligné sur une page, valide toute la vie du processus.
        unsafe { &*(self.base as *const AtomicU32) }
    }

    fn len(&self) -> &AtomicU32 {
        // SAFETY : idem, 4 octets plus loin.
        unsafe { &*(self.base.add(4) as *const AtomicU32) }
    }

    pub fn lock(&self) -> Guard<'_> {
        let me = sys::getpid();
        loop {
            match self
                .holder()
                .compare_exchange(0, me, Ordering::Acquire, Ordering::Relaxed)
            {
                Ok(_) => return Guard { shared: self },
                Err(h) if !sys::alive(h) => {
                    if self
                        .holder()
                        .compare_exchange(h, me, Ordering::Acquire, Ordering::Relaxed)
                        .is_ok()
                    {
                        return Guard { shared: self };
                    }
                }
                Err(_) => sys::yield_now(),
            }
        }
    }

    /// Copie des données, prise sous verrou.
    pub fn snapshot(&self) -> alloc::vec::Vec<u8> {
        self.lock().data().to_vec()
    }
}

impl Guard<'_> {
    pub fn data(&self) -> &[u8] {
        let len = self.shared.len().load(Ordering::Relaxed) as usize;
        // SAFETY : `len` octets écrits après l'en-tête, sous verrou.
        unsafe { core::slice::from_raw_parts(self.shared.base.add(HEADER), len) }
    }

    pub fn free(&self) -> usize {
        SIZE - HEADER - self.data().len()
    }

    /// Ajoute `bytes` s'il reste de la place (vérifié par l'appelant avec `free`).
    pub fn append(&self, bytes: &[u8]) {
        let len = self.data().len();
        if bytes.len() > self.free() {
            return;
        }
        // SAFETY : la zone a la place, vérifié ci-dessus ; accès exclusif sous verrou.
        unsafe {
            core::ptr::copy_nonoverlapping(
                bytes.as_ptr(),
                self.shared.base.add(HEADER + len),
                bytes.len(),
            )
        };
        self.shared
            .len()
            .store((len + bytes.len()) as u32, Ordering::Relaxed);
    }

    pub fn truncate(&self, len: usize) {
        self.shared.len().store(len as u32, Ordering::Relaxed);
    }
}

impl Drop for Guard<'_> {
    fn drop(&mut self) {
        self.shared.holder().store(0, Ordering::Release);
    }
}
