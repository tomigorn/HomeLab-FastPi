FROM rust:1.100-alpine@sha256:1906bb6dd3d6de828a5b0707f06fb35c1f1de4e79c3bceb0193df54e7caa6d32 AS build
ENV CARGO_BUILD_JOBS=2
WORKDIR /src
COPY rust/Cargo.toml rust/Cargo.lock* ./
COPY rust/src ./src
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,target=/src/target,id=backdrop-carousel-target \
    cargo test --release --locked && cargo build --release --locked && cp target/release/backdrop-carousel /backdrop-carousel

FROM scratch
COPY --from=build /backdrop-carousel /backdrop-carousel
USER 65008:65008
EXPOSE 8000
ENTRYPOINT ["/backdrop-carousel"]
