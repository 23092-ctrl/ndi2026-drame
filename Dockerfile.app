# Image complète de l'application (pages, terminal, formulaire) dans le même esprit que
# le défi dRAMe : 70 Ko. L'image rendue pour le défi est celle du Dockerfile principal.
# Étape 1 : un seul binaire statique, sans bibliothèque standard ni libc.
#  1. tiny/ : les pages, rendus et routes de la bibliothèque `ndi` (core + alloc) et un
#     runtime de quelques appels système Linux (fork par connexion, mémoire partagée) ;
#  2. tools/pack.py : le programme est compressé en LZMA avec le filtre x86 de xz ;
#  3. pack/ : un décompresseur de 2 Ko (à la place d'UPX, 4 Ko de moins) l'enveloppe,
#     le restaure à son adresse d'origine au démarrage et lui passe la main.
#  - nightly figé par empreinte (reconstruction identique) ;
#  - core et alloc recompilés pour la taille (build-std, optimize_for_size) ;
#  - opt-level=z sans inlining, panics en arrêt immédiat, ni formatage Debug ni position
#    des panics, ni tables de déroulement, ni build-id, ni RELRO, ni en-têtes de sections ;
#  - Docker compte le fichier par blocs de 4 Ko : le binaire doit tenir en 8 blocs
#    (32 768 octets), contrôlé ci-dessous.
# Version avec la bibliothèque standard (threads) : Dockerfile.stable.
FROM rustlang/rust:nightly-alpine@sha256:af5b7a3caf0e36ed24d96d948e750fb87ad26ae769abfb7be64c1296ed82e8e1 AS build
RUN apk add --no-cache musl-dev python3 && rustup component add rust-src
WORKDIR /src
COPY Cargo.toml ./
COPY src src
COPY assets assets
COPY tiny tiny
COPY pack pack
COPY tools/pack.py tools/
ENV TARGET=x86_64-unknown-linux-musl \
    COMMON="-C relocation-model=static -Zlocation-detail=none -Zfmt-debug=none -Zunstable-options -Cpanic=immediate-abort \
-C force-unwind-tables=no -C link-self-contained=no -C link-arg=-nostartfiles -C link-arg=-nostdlib -C link-arg=-static \
-C link-arg=-Wl,--no-eh-frame-hdr -C link-arg=-Wl,-z,noseparate-code -C link-arg=-Wl,--build-id=none -C link-arg=-Wl,-z,norelro"
RUN cd tiny \
 && RUSTFLAGS="$COMMON -C llvm-args=-inline-threshold=0 -Zcross-crate-inline-threshold=0" \
    cargo build --release --locked --target $TARGET \
      -Z build-std=core,alloc -Z build-std-features=compiler-builtins-mem,optimize_for_size \
 && cd .. && python3 tools/pack.py tiny/target/$TARGET/release/app pack \
 && cd pack \
 && RUSTFLAGS="$COMMON -C link-arg=-Wl,-Ttext-segment=0x8000000" \
    cargo build --release --locked --target $TARGET \
      -Z build-std=core -Z build-std-features=compiler-builtins-mem,optimize_for_size \
 && mkdir /out && cp target/$TARGET/release/app /out/app \
 && python3 ../tools/pack.py --strip /out/app \
 && test $(stat -c%s /out/app) -le 32768

# Étape 2 : image vide, une seule couche, un seul fichier. Pas de dossier /data : il
# coûterait 4 Ko ; pour la persistance, voir le README (volume + DATA_FILE).
FROM scratch
COPY --from=build /out/ /
USER 65534
EXPOSE 8080
ENTRYPOINT ["/app"]
