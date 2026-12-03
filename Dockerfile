# Défi dRAMe : image la plus petite possible, qui contient notre projet : le site
# drame/index.html et le serveur HTTP qui le sert (drame/src/main.rs).
#  - un seul binaire statique de moins de 4 Ko : Rust no_std, sans libc, 13 appels
#    système Linux ; la réponse HTTP complète est fixée à la compilation ;
#  - core recompilé pour la taille (build-std), opt-level=z, LTO, panics en arrêt
#    immédiat, ni tables de déroulement, ni build-id, ni RELRO, ni en-têtes de sections ;
#  - Docker compte chaque fichier par blocs de 4 Ko : le binaire doit tenir dans un
#    seul bloc, contrôlé ci-dessous ;
#  - nightly figé par empreinte (reconstruction identique).
FROM rustlang/rust:nightly-alpine@sha256:af5b7a3caf0e36ed24d96d948e750fb87ad26ae769abfb7be64c1296ed82e8e1 AS build
RUN apk add --no-cache musl-dev && rustup component add rust-src
WORKDIR /src
COPY drame .
RUN RUSTFLAGS="-C relocation-model=static -Zlocation-detail=none -Zfmt-debug=none -Zunstable-options -Cpanic=immediate-abort \
-C force-unwind-tables=no -C link-self-contained=no -C link-arg=-nostartfiles -C link-arg=-nostdlib -C link-arg=-static \
-C link-arg=-Wl,--no-eh-frame-hdr -C link-arg=-Wl,-z,noseparate-code -C link-arg=-Wl,--build-id=none -C link-arg=-Wl,-z,norelro" \
    cargo build --release --locked --target x86_64-unknown-linux-musl \
      -Z build-std=core -Z build-std-features=compiler-builtins-mem,optimize_for_size \
 && mkdir /out && cp target/x86_64-unknown-linux-musl/release/app /out/app \
 && strip --strip-section-headers /out/app \
 && ls -l /out/app && test $(stat -c%s /out/app) -le 4096

# Étape 2 : image vide, une seule couche, un seul fichier.
FROM scratch
COPY --from=build /out/ /
USER 65534
EXPOSE 8080
ENTRYPOINT ["/app"]
