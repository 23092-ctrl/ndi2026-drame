# Défi dRAMe : image la plus petite possible, qui contient tout le projet.
# Étape 1 : binaire Rust statique (musl), zéro dépendance, optimisé pour la taille.
#  - nightly figé par empreinte (reconstruction identique) ;
#  - bibliothèque standard recompilée pour la taille (build-std, optimize_for_size) ;
#  - opt-level=s, panics en arrêt immédiat, ni formatage Debug ni position des panics ;
#  - compression UPX.
# Repli sur Rust stable : Dockerfile.stable.
FROM rustlang/rust:nightly-alpine@sha256:af5b7a3caf0e36ed24d96d948e750fb87ad26ae769abfb7be64c1296ed82e8e1 AS build
RUN apk add --no-cache musl-dev upx && rustup component add rust-src
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src src
COPY assets assets
ENV CARGO_PROFILE_RELEASE_OPT_LEVEL=s \
    RUSTFLAGS="-C relocation-model=static -Zlocation-detail=none -Zfmt-debug=none -Zunstable-options -Cpanic=immediate-abort"
RUN cargo build --release --target x86_64-unknown-linux-musl \
      -Z build-std=std,panic_abort -Z build-std-features=optimize_for_size \
 && mkdir -p /out/data \
 && cp target/x86_64-unknown-linux-musl/release/app /out/app \
 && upx --best --lzma /out/app \
 && chown 65534:65534 /out/data

# Étape 2 : image vide, une seule couche (le binaire + /data inscriptible pour DATA_FILE).
FROM scratch
COPY --from=build /out/ /
USER 65534
EXPOSE 8080
ENTRYPOINT ["/app"]
