//! Serveur de l'image dRAMe : un processus fils par connexion (`fork`), données
//! partagées entre processus dans une zone `mmap` partagée, au format TSV.
//!
//! Pourquoi des processus plutôt que des threads : sans libc, `fork` est un seul
//! appel système ; chaque requête a sa propre mémoire, rendue entière à sa fin ; un
//! client lent ou une erreur ne touche que son processus.
#![no_std]
#![no_main]

extern crate alloc;

mod heap;
mod shared;
mod sys;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use ndi::data::{from_tsv, to_tsv, Store, DEMO_TSV};
use ndi::http::{self, Response};

#[global_allocator]
static HEAP: heap::Bump = heap::Bump::new();

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    sys::exit(101)
}

/// Durée de vie maximale d'un processus fils (client très lent, animation comprise).
const CHILD_LIFETIME_SECS: usize = 30;

static mut ENVP: *const *const u8 = core::ptr::null();

/// Point d'entrée du noyau : la pile contient argc, argv, NULL, envp, NULL.
#[unsafe(naked)]
#[unsafe(no_mangle)]
unsafe extern "C" fn _start() -> ! {
    core::arch::naked_asm!("mov rdi, rsp", "and rsp, -16", "call {}", "ud2", sym start)
}

unsafe extern "C" fn start(sp: *const usize) -> ! {
    let argc = *sp;
    ENVP = sp.add(argc + 2) as *const *const u8;
    main()
}

fn env(name: &str) -> Option<&'static [u8]> {
    // SAFETY : ENVP est écrit une fois au démarrage ; chaînes terminées par un octet nul.
    unsafe {
        let mut p = ENVP;
        while !(*p).is_null() {
            let s = core::ffi::CStr::from_ptr(*p as *const core::ffi::c_char).to_bytes();
            if let Some(v) = s
                .strip_prefix(name.as_bytes())
                .and_then(|r| r.strip_prefix(b"="))
            {
                return Some(v);
            }
            p = p.add(1);
        }
    }
    None
}

fn print(fd: i32, s: &str) {
    sys::write_all(fd, s.as_bytes(), false);
}

/// Erreur de démarrage : message explicite et code de sortie 1, comme la version std.
fn fail(what: &str, why: &str) -> ! {
    print(2, &format!("erreur : {what} : {why}\n"));
    sys::exit(1)
}

fn errno(e: isize) -> String {
    match -e {
        13 => "permission refusée".into(),
        98 => "adresse déjà utilisée".into(),
        n => format!("errno {n}"),
    }
}

fn read_file(path: &[u8]) -> Result<Vec<u8>, isize> {
    let fd = sys::open(path, false);
    if fd < 0 {
        return Err(fd);
    }
    let (mut out, mut buf) = (Vec::new(), [0u8; 4096]);
    loop {
        match sys::read(fd as i32, &mut buf) {
            0 => break,
            n if n < 0 => {
                sys::close(fd as i32);
                return Err(n);
            }
            n => out.extend_from_slice(&buf[..n as usize]),
        }
    }
    sys::close(fd as i32);
    Ok(out)
}

/// Écriture atomique : fichier temporaire puis renommage (chemins terminés par un nul).
fn save(file: &[u8], data: &[u8]) -> bool {
    let tmp = [&file[..file.len() - 1], b".tmp\0"].concat();
    let fd = sys::open(&tmp, true);
    if fd < 0 {
        return false;
    }
    let ok = sys::write_all(fd as i32, data, false);
    sys::close(fd as i32);
    ok && sys::rename(&tmp, file) == 0
}

fn proc_status() -> Option<String> {
    read_file(b"/proc/self/status\0")
        .ok()
        .map(|b| String::from_utf8_lossy(&b).into_owned())
}

fn main() -> ! {
    let port = match env("PORT") {
        None => 8080,
        Some(p) => core::str::from_utf8(p)
            .ok()
            .and_then(|p| p.parse::<u16>().ok())
            .unwrap_or_else(|| fail("PORT", "nombre de 0 à 65535 attendu")),
    };
    let file = env("DATA_FILE").map(|f| [f, b"\0"].concat());
    let initial = match &file {
        None => DEMO_TSV.into(),
        Some(f) => match read_file(f) {
            Ok(b) => {
                let s = String::from_utf8_lossy(&b).into_owned();
                if let Err(n) = from_tsv(&s) {
                    fail("DATA_FILE", &format!("ligne {n} invalide"));
                }
                s
            }
            Err(sys::ENOENT) => DEMO_TSV.into(),
            Err(e) => fail("DATA_FILE", &errno(e)),
        },
    };
    let shared = shared::Shared::new(initial.as_bytes())
        .unwrap_or_else(|| fail("mémoire partagée", "mmap impossible"));

    let addr = format!("0.0.0.0:{port}");
    let fd = sys::socket_tcp();
    if fd < 0 {
        fail(&addr, &errno(fd));
    }
    let fd = fd as i32;
    sys::set_option(fd, 2, &1i32.to_ne_bytes()); // SO_REUSEADDR
    let e = sys::bind_any(fd, port);
    if e < 0 {
        fail(&addr, &errno(e));
    }
    sys::listen(fd);
    print(1, &format!("écoute sur http://{addr}\n"));

    // Boucle du parent : aucune allocation, il ne fait qu'accepter et déléguer.
    let mut active = 0usize;
    loop {
        while sys::reap() > 0 {
            active -= 1;
        }
        let c = sys::accept(fd);
        if c < 0 {
            continue;
        }
        let c = c as i32;
        if active >= http::MAX_CONNECTIONS {
            sys::write_all(c, BUSY, true);
            sys::close(c);
            continue;
        }
        match sys::fork() {
            0 => {
                sys::close(fd);
                connection(c, &shared, file.as_deref());
                sys::exit(0)
            }
            pid if pid > 0 => active += 1,
            _ => {
                sys::write_all(c, BUSY, true);
            }
        }
        sys::close(c);
    }
}

const BUSY: &[u8] = b"HTTP/1.1 503 Service Unavailable\r\nContent-Type: text/plain\r\nContent-Length: 15\r\nConnection: close\r\n\r\nServeur occup\xc3\xa9\n";

/// Lit la requête : en-têtes jusqu'à la ligne vide (8 Ko au plus), puis le corps annoncé.
fn read_request(fd: i32) -> Result<http::Request, u16> {
    let mut buf = Vec::with_capacity(2048);
    let mut chunk = [0u8; 2048];
    let end = loop {
        if let Some(i) = buf.windows(2).position(|w| w == b"\n\n") {
            break (i + 1, i + 2);
        }
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break (i + 2, i + 4);
        }
        if buf.len() > http::MAX_HEAD {
            return Err(431);
        }
        match sys::read(fd, &mut chunk) {
            n if n <= 0 => return Err(400),
            n => buf.extend_from_slice(&chunk[..n as usize]),
        }
    };
    if end.0 > http::MAX_HEAD {
        return Err(431);
    }
    let mut req = http::parse_head(&String::from_utf8_lossy(&buf[..end.0]))?;
    let len = http::body_length(&req)?;
    let mut body = buf.split_off(end.1);
    while body.len() < len {
        match sys::read(fd, &mut chunk) {
            n if n <= 0 => return Err(400),
            n => body.extend_from_slice(&chunk[..n as usize]),
        }
    }
    body.truncate(len);
    req.body = body;
    Ok(req)
}

fn connection(fd: i32, shared: &shared::Shared, file: Option<&[u8]>) {
    sys::alarm(CHILD_LIFETIME_SECS);
    let mut tv = [0u8; 16]; // struct timeval { tv_sec, tv_usec = 0 }
    tv[..8].copy_from_slice(&(http::TIMEOUT_SECS as i64).to_ne_bytes());
    sys::set_option(fd, 20, &tv); // SO_RCVTIMEO
    sys::set_option(fd, 21, &tv); // SO_SNDTIMEO
    let (res, head_only) = match read_request(fd) {
        Ok(req) => {
            let res = if req.method == "POST" {
                write_request(shared, file, &req)
            } else {
                let store = Store::new(load(&shared.snapshot()));
                ndi::handle_with(&store, &req, proc_status)
            };
            (res, req.method == "HEAD")
        }
        Err(code) => (Response::new(code, "text/plain", http::reason(code)), false),
    };
    if !sys::write_all(fd, http::head(&res).as_bytes(), true) || head_only {
        return;
    }
    if !sys::write_all(fd, &res.body, true) {
        return;
    }
    for (delay, frame) in &res.frames {
        sys::sleep_ms(*delay);
        if !sys::write_all(fd, frame, true) {
            return;
        }
    }
}

fn load(tsv: &[u8]) -> Vec<ndi::data::Item> {
    from_tsv(&String::from_utf8_lossy(tsv)).unwrap_or_default()
}

/// Écriture sous verrou : charge, traite, ajoute la nouvelle ligne et enregistre.
fn write_request(shared: &shared::Shared, file: Option<&[u8]>, req: &http::Request) -> Response {
    let guard = shared.lock();
    if guard.free() < 1024 {
        return Response::new(507, "text/plain; charset=utf-8", "Stockage plein\n");
    }
    let store = Store::new(load(guard.data()));
    let before = store.len();
    let res = ndi::handle_with(&store, req, proc_status);
    if store.len() > before {
        let line = store.with_items(|i| to_tsv(&i[before..]));
        guard.append(line.as_bytes());
        if let Some(f) = file {
            if !save(f, guard.data()) {
                guard.truncate(guard.data().len() - line.len());
                return Response::new(
                    500,
                    "text/plain; charset=utf-8",
                    "Enregistrement impossible\n",
                );
            }
        }
    }
    res
}
