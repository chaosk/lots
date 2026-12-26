FROM node:24-trixie-slim AS voice
WORKDIR /src/voice
COPY voice/package.json voice/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY voice/ ./
RUN npm run build

FROM rust:1.100.1-trixie AS build
WORKDIR /src
# rust-toolchain.toml picks the compiler and adds the wasm target.
COPY rust-toolchain.toml .
RUN rustup toolchain install \
    && cargo install cargo-leptos --locked --version 0.3.14 --debug
COPY . .
COPY --from=voice /src/app/public/ ./app/public/
# --precompress leaves .br and .gz copies beside the files browsers load.
RUN LEPTOS_HASH_FILES=true cargo leptos build --release --precompress

FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /lots
# Leptos reads the hashed file names from beside the program.
COPY --from=build /src/target/release/lots /src/target/release/hash.txt ./
COPY --from=build /src/target/site ./site
USER 65532:65532
ENV LOTS_LISTEN=0.0.0.0:4000 \
    LEPTOS_OUTPUT_NAME=lots \
    LEPTOS_SITE_ROOT=/lots/site \
    LEPTOS_HASH_FILES=true
EXPOSE 4000
ENTRYPOINT ["/lots/lots"]
