FROM rust:1.100-alpine@sha256:68c96a48cf7f805dc474b7f73379b03b79753d9894bf35d2fbdfa5c59b06e8b0 AS build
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
