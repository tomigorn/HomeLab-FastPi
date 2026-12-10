# Static musl binary; cargo test gates every build.
# Target bin: the binary for /usr/local/bin/status-exporter on the host.
FROM rust:1-alpine@sha256:8d0e82abfdf9a38071e07cabc5afba4ddbe077631a80e4e742a760c38beadc33 AS build
RUN apk add --no-cache musl-dev
ARG CARGO_BUILD_JOBS=2
ENV CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS} CARGO_TERM_COLOR=never
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src src
RUN --mount=type=cache,target=/usr/local/cargo/registry,id=status-exporter-registry \
    --mount=type=cache,target=/src/target,id=status-exporter-target \
    cargo test --release --locked && cargo build --release --locked && cp target/release/status-exporter /status-exporter

FROM scratch AS bin
COPY --from=build /status-exporter /status-exporter
