# Rust build (tests run here), then a scratch image with only the static binary.
FROM rust:1-alpine@sha256:8d4d01b8a90fa378730b35ca7a07c6dae02c95a3b4ca5e4905807206f26ae997 AS build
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
