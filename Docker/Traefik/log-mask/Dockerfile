# Static musl binary for /usr/local/bin/traefik-log-mask on the host; cargo test gates every build.
# Build: docker build --target bin --output type=local,dest=bin .
FROM rust:1-alpine@sha256:8d0e82abfdf9a38071e07cabc5afba4ddbe077631a80e4e742a760c38beadc33 AS build
RUN apk add --no-cache musl-dev
ARG CARGO_BUILD_JOBS=2
ENV CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS} CARGO_TERM_COLOR=never
WORKDIR /src/traefik-log-mask
COPY Cargo.toml Cargo.lock ./
COPY src src
COPY tests tests
RUN --mount=type=cache,target=/src/traefik-log-mask/target,id=traefik-log-mask-target \
    cargo test --release --locked && cargo build --release --locked && cp target/release/traefik-log-mask /traefik-log-mask

FROM scratch AS bin
COPY --from=build /traefik-log-mask /traefik-log-mask
