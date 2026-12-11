# syntax=docker/dockerfile:1

# ---- build -------------------------------------------------------------------
# Alpine's default target is x86_64-unknown-linux-musl, so the release binary is
# fully static. build-base/perl cover the C bits (QuickJS via cc, ring asm).
FROM rust:1.95-alpine AS build
RUN apk add --no-cache build-base perl
WORKDIR /src

# Compile the static frontend/docs (pulled in with include_str!) and the API.
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY frontend ./frontend
COPY docs ./docs

RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/git \
    --mount=type=cache,target=/src/target \
    RUSTFLAGS="-C strip=symbols" cargo build --release --locked \
    && mkdir -p /out \
    && cp target/release/media-profile-api /out/media-profile-api

# ---- runtime -----------------------------------------------------------------
# Static musl binary: no libc, CA store, shell or package manager. rustls uses
# bundled webpki roots, so no system certificates are required.
FROM scratch

WORKDIR /app
COPY --from=build /out/media-profile-api /app/media-profile-api
# Source scripts are loaded at runtime, not embedded.
COPY scripts /app/scripts

# All settings come from /app/config.json (mount it read-only); the binary reads
# `config.json` from its working directory by default.
EXPOSE 3201
ENTRYPOINT ["/app/media-profile-api", "/app/config.json"]
