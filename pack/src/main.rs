//! Décompresseur LZMA minimal (d'après la spécification de référence LzmaSpec,
//! domaine public), réglages fixes lp = pb = 0 choisis par `tools/pack.py`.
#![no_std]
#![no_main]

mod params;
use params::*;

static PAYLOAD: &[u8] = include_bytes!("../payload.bin");

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

/// Le noyau donne la main ici : la pile (argc, argv, envp) est gardée dans rbx,
/// registre préservé par `unpack`, puis rendue telle quelle au programme.
#[unsafe(naked)]
#[unsafe(no_mangle)]
unsafe extern "C" fn _start() -> ! {
    core::arch::naked_asm!(
        "mov rbx, rsp",
        "and rsp, -16",
        "call {}",
        "mov rsp, rbx",
        "xor edx, edx",
        "jmp rax",
        sym unpack
    )
}

unsafe fn syscall(n: usize, a: usize, b: usize, c: usize, d: usize) -> usize {
    let r;
    core::arch::asm!("syscall", inlateout("rax") n => r, in("rdi") a, in("rsi") b,
        in("rdx") c, in("r10") d, in("r8") usize::MAX, in("r9") 0,
        lateout("rcx") _, lateout("r11") _, options(nostack));
    r
}

/// Décodeur d'intervalle. Les accès se font sans contrôle de bornes : la charge est
/// produite au build par tools/pack.py, jamais par une source extérieure, et chaque
/// contrôle coûterait des octets au binaire.
struct Rc {
    range: u32,
    code: u32,
    src: *const u8,
    p: *mut u16,
}

impl Rc {
    unsafe fn normalize(&mut self) {
        if self.range < 1 << 24 {
            self.range <<= 8;
            self.code = (self.code << 8) | *self.src as u32;
            self.src = self.src.add(1);
        }
    }

    /// Décode un bit avec la probabilité numéro `i`.
    unsafe fn bit(&mut self, i: usize) -> usize {
        let p = &mut *self.p.add(i);
        let bound = (self.range >> 11) * *p as u32;
        let bit = if self.code < bound {
            self.range = bound;
            *p += (2048 - *p) >> 5;
            0
        } else {
            self.range -= bound;
            self.code -= bound;
            *p -= *p >> 5;
            1
        };
        self.normalize();
        bit
    }

    unsafe fn direct(&mut self, n: u32) -> usize {
        let mut r = 0;
        for _ in 0..n {
            self.range >>= 1;
            self.code = self.code.wrapping_sub(self.range);
            let t = 0u32.wrapping_sub(self.code >> 31);
            self.code = self.code.wrapping_add(self.range & t);
            self.normalize();
            r = (r << 1) + t.wrapping_add(1) as usize;
        }
        r
    }

    unsafe fn tree(&mut self, base: usize, n: u32) -> usize {
        let mut m = 1;
        for _ in 0..n {
            m = (m << 1) + self.bit(base + m);
        }
        m - (1 << n)
    }

    unsafe fn reverse(&mut self, base: usize, n: u32) -> usize {
        let (mut m, mut s) = (1, 0);
        for i in 0..n {
            let b = self.bit(base + m);
            m = (m << 1) + b;
            s |= b << i;
        }
        s
    }

    /// Longueur : choix, choix 2, bas (3 bits), milieu (3 bits), haut (8 bits).
    unsafe fn len(&mut self, base: usize) -> usize {
        if self.bit(base) == 0 {
            self.tree(base + 2, 3)
        } else if self.bit(base + 1) == 0 {
            8 + self.tree(base + 10, 3)
        } else {
            16 + self.tree(base + 18, 8)
        }
    }
}

// Disposition des probabilités (pb = 0 : un seul état de position).
const IS_MATCH: usize = 0;
const IS_REP: usize = 12;
const IS_REP_G0: usize = 24;
const IS_REP_G1: usize = 36;
const IS_REP_G2: usize = 48;
const IS_REP0_LONG: usize = 60;
const POS_SLOT: usize = 72;
const SPEC_POS: usize = POS_SLOT + 4 * 64;
const ALIGN: usize = SPEC_POS + 115;
const LEN: usize = ALIGN + 16;
const REP_LEN: usize = LEN + 274;
const LITERAL: usize = REP_LEN + 274;
const PROBS: usize = LITERAL + (0x300 << LC);

/// Décompresse la charge dans `out` (SIZE octets).
unsafe fn decode(out: *mut u8) {
    let mut probs = [1024u16; PROBS];
    let mut rc = Rc {
        range: u32::MAX,
        code: 0,
        src: PAYLOAD.as_ptr().add(1),
        p: probs.as_mut_ptr(),
    };
    for _ in 0..4 {
        rc.code = (rc.code << 8) | *rc.src as u32;
        rc.src = rc.src.add(1);
    }
    let (mut state, mut rep) = (0usize, [0usize; 4]);
    let mut pos = 0;
    let at = |pos: usize, d: usize| *out.add(pos - d - 1);
    while pos < SIZE {
        if rc.bit(IS_MATCH + state) == 0 {
            let prev = if pos > 0 { at(pos, 0) } else { 0 } as usize;
            let lit = LITERAL + 0x300 * (prev >> (8 - LC));
            let mut s = 1;
            if state >= 7 {
                let mut m = at(pos, rep[0]) as usize;
                while s < 0x100 {
                    let mb = (m >> 7) & 1;
                    m <<= 1;
                    let b = rc.bit(lit + ((1 + mb) << 8) + s);
                    s = (s << 1) | b;
                    if mb != b {
                        break;
                    }
                }
            }
            while s < 0x100 {
                s = (s << 1) | rc.bit(lit + s);
            }
            *out.add(pos) = s as u8;
            pos += 1;
            state = if state < 4 {
                0
            } else if state < 10 {
                state - 3
            } else {
                state - 6
            };
            continue;
        }
        let len;
        if rc.bit(IS_REP + state) != 0 {
            if rc.bit(IS_REP_G0 + state) == 0 {
                if rc.bit(IS_REP0_LONG + state) == 0 {
                    state = if state < 7 { 9 } else { 11 };
                    *out.add(pos) = at(pos, rep[0]);
                    pos += 1;
                    continue;
                }
            } else {
                let i = if rc.bit(IS_REP_G1 + state) == 0 {
                    1
                } else if rc.bit(IS_REP_G2 + state) == 0 {
                    2
                } else {
                    3
                };
                rep[..=i].rotate_right(1);
            }
            len = rc.len(REP_LEN);
            state = if state < 7 { 8 } else { 11 };
        } else {
            rep.rotate_right(1);
            len = rc.len(LEN);
            state = if state < 7 { 7 } else { 10 };
            let slot = rc.tree(POS_SLOT + 64 * len.min(3), 6);
            rep[0] = if slot < 4 {
                slot
            } else {
                let n = (slot >> 1) as u32 - 1;
                let d = (2 | (slot & 1)) << n;
                if slot < 14 {
                    d + rc.reverse(SPEC_POS + d - slot, n)
                } else {
                    d + (rc.direct(n - 4) << 4) + rc.reverse(ALIGN, 4)
                }
            };
            if rep[0] as u32 == u32::MAX {
                break;
            }
        }
        for _ in 0..len + 2 {
            if pos >= SIZE {
                break;
            }
            *out.add(pos) = at(pos, rep[0]);
            pos += 1;
        }
    }
}

/// Décodeur du filtre x86 (BCJ) de xz : adresses absolues des call/jmp → relatives.
/// Port de liblzma/simple/x86.c, validé contre xz par tools/pack.py.
fn unfilter(b: &mut [u8]) {
    const ALLOWED: u8 = 0b0001_0111; // bit n : état n autorisé
    const BIT: [u32; 8] = [0, 1, 2, 2, 3, 3, 3, 3];
    let ms = |x: u8| x == 0 || x == 0xFF;
    let (mut mask, mut prev) = (0u32, 5u32.wrapping_neg());
    let mut i = 0;
    while i + 5 <= b.len() {
        if b[i] != 0xE8 && b[i] != 0xE9 {
            i += 1;
            continue;
        }
        let off = (i as u32).wrapping_sub(prev);
        prev = i as u32;
        if off > 5 {
            mask = 0;
        } else {
            for _ in 0..off {
                mask = (mask & 0x77) << 1;
            }
        }
        let x = b[i + 4];
        if ms(x) && ALLOWED >> ((mask >> 1) & 7) & 1 != 0 && mask >> 1 < 0x10 {
            let mut src = u32::from_le_bytes([b[i + 1], b[i + 2], b[i + 3], x]);
            let dest = loop {
                let dest = src.wrapping_sub(i as u32 + 5);
                if mask == 0 {
                    break dest;
                }
                let j = BIT[(mask >> 1) as usize];
                if !ms((dest >> (24 - j * 8)) as u8) {
                    break dest;
                }
                src = dest ^ ((1u32 << (32 - j * 8)) - 1);
            };
            let mut d = dest.to_le_bytes();
            d[3] = !(((dest >> 24) & 1) as u8).wrapping_sub(1);
            b[i + 1..i + 5].copy_from_slice(&d);
            i += 5;
            mask = 0;
        } else {
            i += 1;
            mask |= 1;
            if ms(x) {
                mask |= 0x10;
            }
        }
    }
}

unsafe extern "C" fn unpack() -> usize {
    // mmap fixe, lecture + écriture + exécution, à l'adresse d'origine du programme.
    syscall(9, BASE, SIZE, 7, 0x32);
    decode(BASE as *mut u8);
    unfilter(core::slice::from_raw_parts_mut(BASE as *mut u8, SIZE));
    // Le code redevient lecture + exécution seulement.
    syscall(10, BASE, TEXT_LEN, 5, 0);
    ENTRY
}
