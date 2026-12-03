//! Appels système Linux x86_64, sans libc.

use core::arch::asm;

pub const EINTR: isize = -4;
pub const ENOENT: isize = -2;
pub const ESRCH: isize = -3;

/// # Safety
/// Les arguments doivent respecter le contrat de l'appel système `n`.
#[inline(always)]
pub unsafe fn syscall(n: usize, a: [usize; 6]) -> isize {
    let ret: isize;
    asm!(
        "syscall",
        inlateout("rax") n as isize => ret,
        in("rdi") a[0], in("rsi") a[1], in("rdx") a[2],
        in("r10") a[3], in("r8") a[4], in("r9") a[5],
        lateout("rcx") _, lateout("r11") _,
        options(nostack),
    );
    ret
}

fn sc(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize) -> isize {
    // SAFETY : les enveloppes ci-dessous ne passent que des pointeurs valides.
    unsafe { syscall(n, [a, b, c, d, e, 0]) }
}

pub fn read(fd: i32, buf: &mut [u8]) -> isize {
    loop {
        let n = sc(0, fd as usize, buf.as_mut_ptr() as usize, buf.len(), 0, 0);
        if n != EINTR {
            return n;
        }
    }
}

/// Écrit tout le tampon ; `false` si le pair a fermé ou en cas d'erreur.
/// `sendto` avec MSG_NOSIGNAL sur les sockets : pas de SIGPIPE.
pub fn write_all(fd: i32, mut buf: &[u8], socket: bool) -> bool {
    while !buf.is_empty() {
        let n = if socket {
            sc(44, fd as usize, buf.as_ptr() as usize, buf.len(), 0x4000, 0)
        } else {
            sc(1, fd as usize, buf.as_ptr() as usize, buf.len(), 0, 0)
        };
        match n {
            EINTR => continue,
            n if n <= 0 => return false,
            n => buf = &buf[n as usize..],
        }
    }
    true
}

pub fn close(fd: i32) {
    sc(3, fd as usize, 0, 0, 0, 0);
}

/// Mémoire anonyme, privée ou partagée entre processus (après `fork`).
pub fn mmap(len: usize, shared: bool) -> Option<*mut u8> {
    let flags = if shared { 0x21 } else { 0x22 }; // MAP_SHARED|ANON / MAP_PRIVATE|ANON
                                                  // SAFETY : mmap anonyme, aucun pointeur fourni.
    let p = unsafe { syscall(9, [0, len, 3, flags, usize::MAX, 0]) };
    (p > 0).then_some(p as *mut u8)
}

pub fn socket_tcp() -> isize {
    sc(41, 2, 1 | 0x80000, 0, 0, 0) // AF_INET, SOCK_STREAM | SOCK_CLOEXEC
}

pub fn set_option(fd: i32, name: usize, value: &[u8]) -> isize {
    sc(
        54,
        fd as usize,
        1,
        name,
        value.as_ptr() as usize,
        value.len(),
    ) // SOL_SOCKET
}

pub fn bind_any(fd: i32, port: u16) -> isize {
    let mut addr = [0u8; 16]; // sockaddr_in : AF_INET, port (big-endian), 0.0.0.0
    addr[0] = 2;
    addr[2..4].copy_from_slice(&port.to_be_bytes());
    sc(49, fd as usize, addr.as_ptr() as usize, 16, 0, 0)
}

pub fn listen(fd: i32) -> isize {
    sc(50, fd as usize, 128, 0, 0, 0)
}

pub fn accept(fd: i32) -> isize {
    sc(288, fd as usize, 0, 0, 0x80000, 0) // accept4(SOCK_CLOEXEC)
}

pub fn fork() -> isize {
    sc(57, 0, 0, 0, 0, 0)
}

/// Récupère un enfant terminé sans attendre ; > 0 si un enfant a été récupéré.
pub fn reap() -> isize {
    sc(61, usize::MAX, 0, 1, 0, 0) // wait4(-1, NULL, WNOHANG, NULL)
}

pub fn sleep_ms(ms: u64) {
    let ts = [(ms / 1000) as i64, ((ms % 1000) * 1_000_000) as i64];
    sc(35, ts.as_ptr() as usize, 0, 0, 0, 0);
}

/// SIGALRM après `secs` secondes : action par défaut, fin du processus.
pub fn alarm(secs: usize) {
    sc(37, secs, 0, 0, 0, 0);
}

pub fn getpid() -> u32 {
    sc(39, 0, 0, 0, 0, 0) as u32
}

/// `true` si le processus `pid` existe encore.
pub fn alive(pid: u32) -> bool {
    sc(62, pid as usize, 0, 0, 0, 0) != ESRCH
}

pub fn yield_now() {
    sc(24, 0, 0, 0, 0, 0);
}

/// `path` doit se terminer par un octet nul.
pub fn open(path: &[u8], write: bool) -> isize {
    let flags = if write { 0x1 | 0x40 | 0x200 } else { 0 } | 0x80000; // O_WRONLY|O_CREAT|O_TRUNC
    sc(2, path.as_ptr() as usize, flags, 0o644, 0, 0)
}

/// Les deux chemins doivent se terminer par un octet nul.
pub fn rename(from: &[u8], to: &[u8]) -> isize {
    sc(82, from.as_ptr() as usize, to.as_ptr() as usize, 0, 0, 0)
}

pub fn exit(code: i32) -> ! {
    // exit_group ne revient jamais.
    sc(231, code as usize, 0, 0, 0, 0);
    unreachable!()
}
