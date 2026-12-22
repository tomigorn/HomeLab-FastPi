# Rust build (tests run here), then a scratch image with only the static binary.
FROM rust:1-alpine@sha256:1906bb6dd3d6de828a5b0707f06fb35c1f1de4e79c3bceb0193df54e7caa6d32 AS build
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
