# Static musl binary for /usr/local/bin/abr-bar-usage on the host; cargo test gates every build.
# Build: docker build --build-context abr-bar=../abr-bar --target bin --output type=local,dest=<dir> .  (the tests read ../abr-bar/limits.toml)
FROM rust:1-alpine@sha256:8d0e82abfdf9a38071e07cabc5afba4ddbe077631a80e4e742a760c38beadc33 AS build
RUN apk add --no-cache musl-dev
ARG CARGO_BUILD_JOBS=2
ENV CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS} CARGO_TERM_COLOR=never
WORKDIR /src/abr-bar-usage
COPY --from=abr-bar limits.toml /src/abr-bar/limits.toml
COPY Cargo.toml Cargo.lock ./
COPY src src
RUN --mount=type=cache,target=/usr/local/cargo/registry,id=abr-bar-usage-registry \
    --mount=type=cache,target=/src/abr-bar-usage/target,id=abr-bar-usage-target \
    cargo test --release --locked && cargo build --release --locked && cp target/release/abr-bar-usage /abr-bar-usage

FROM scratch AS bin
COPY --from=build /abr-bar-usage /abr-bar-usage
