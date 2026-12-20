# Rust build (tests run here), then a scratch image with only the static binary.
FROM rust:1-alpine@sha256:68c96a48cf7f805dc474b7f73379b03b79753d9894bf35d2fbdfa5c59b06e8b0 AS build
RUN apk add --no-cache musl-dev
ENV CARGO_BUILD_JOBS=2 CARGO_TERM_COLOR=never
WORKDIR /src
COPY rust/Cargo.toml rust/Cargo.lock ./
COPY rust/src ./src
RUN --mount=type=cache,target=/usr/local/cargo/registry,id=ai-server-waker-registry \
    --mount=type=cache,target=/src/target,id=ai-server-waker-target \
    cargo test --release --locked && cargo build --release --locked \
 && cp target/release/ai-server-waker /ai-server-waker

FROM scratch
COPY --from=build /ai-server-waker /ai-server-waker
USER 65070:65070
ENTRYPOINT ["/ai-server-waker"]
