//! Serveur du défi dRAMe : répond à toute requête par la page `index.html`.
//!
//! - réponse HTTP complète fixée à la compilation : aucune allocation, aucun tas ;
//! - un processus par connexion (`fork`) : un client lent ne bloque pas les autres ;
//! - 9 appels système Linux x86_64, sans bibliothèque standard ni libc.
#![no_std]
#![no_main]

use core::arch::asm;

/// Sans Content-Length : avec `Connection: close`, la fin de la page est la fin de la connexion.
static RESPONSE: &str = concat!(
    "HTTP/1.1 200 OK\r\n",
    "Content-Type: text/html; charset=utf-8\r\n",
    "Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'\r\n",
    "Connection: close\r\n\r\n",
    include_str!("../index.html")
);

const PORT: u16 = 8080;
/// Durée de vie maximale d'un processus fils (client muet).
const CHILD_SECS: usize = 5;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    exit(101)
}

/// Appel système `n` ; r9 toujours nul (aucun appel utilisé n'a de 6e argument).
fn sys(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize) -> isize {
    let r;
    // SAFETY : chaque appel ci-dessous ne passe que des pointeurs valides.
    unsafe {
        asm!("syscall", inlateout("rax") n => r, in("rdi") a, in("rsi") b, in("rdx") c,
            in("r10") d, in("r8") e, in("r9") 0, lateout("rcx") _, lateout("r11") _, options(nostack));
    }
    r
}

fn write(fd: usize, s: &[u8]) {
    sys(44, fd, s.as_ptr() as usize, s.len(), 0x4000, 0); // sendto, MSG_NOSIGNAL
}

fn exit(code: usize) -> ! {
    sys(60, code, 0, 0, 0, 0);
    unreachable!()
}

#[unsafe(no_mangle)]
extern "C" fn _start() -> ! {
    let fd = sys(41, 2, 1, 0, 0, 0) as usize; // socket(AF_INET, SOCK_STREAM)
    let one = 1u32;
    sys(54, fd, 1, 2, &one as *const u32 as usize, 4); // SO_REUSEADDR
    let mut addr = [0u8; 16]; // sockaddr_in 0.0.0.0:8080
    addr[0] = 2;
    addr[2..4].copy_from_slice(&PORT.to_be_bytes());
    if sys(49, fd, addr.as_ptr() as usize, 16, 0, 0) < 0 || sys(50, fd, 64, 0, 0, 0) < 0 {
        let err = b"erreur : port 8080 indisponible\n";
        sys(1, 2, err.as_ptr() as usize, err.len(), 0, 0);
        exit(1);
    }
    // SIGCHLD ignoré : le noyau récupère seul les processus fils terminés.
    let ignore = [1usize, 0, 0, 0]; // sa_handler = SIG_IGN
    sys(13, 17, ignore.as_ptr() as usize, 0, 8, 0);
    let msg = "écoute sur http://0.0.0.0:8080\n";
    sys(1, 1, msg.as_ptr() as usize, msg.len(), 0, 0);
    loop {
        let c = sys(43, fd, 0, 0, 0, 0); // accept
        if c < 0 {
            continue;
        }
        if sys(57, 0, 0, 0, 0, 0) == 0 {
            // Fils : lit la requête (au plus 2 Ko, le reste est ignoré), répond, se termine.
            sys(37, CHILD_SECS, 0, 0, 0, 0); // alarm
            let mut buf = [0u8; 2048];
            sys(0, c as usize, buf.as_mut_ptr() as usize, buf.len(), 0, 0);
            write(c as usize, RESPONSE.as_bytes());
            exit(0);
        }
        sys(3, c as usize, 0, 0, 0, 0); // close
    }
}
