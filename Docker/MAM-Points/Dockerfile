# Static musl binary on scratch; cargo test gates every build.
# Targets: bin (the binary for /usr/local/bin/mam-points on the host), default = the page image.
FROM rust:1-alpine@sha256:8d0e82abfdf9a38071e07cabc5afba4ddbe077631a80e4e742a760c38beadc33 AS build
RUN apk add --no-cache musl-dev
ARG CARGO_BUILD_JOBS=2
ENV CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS} CARGO_TERM_COLOR=never
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src src
RUN --mount=type=cache,target=/usr/local/cargo/registry,id=mam-points-registry \
    --mount=type=cache,target=/src/target,id=mam-points-target \
    cargo test --release --locked && cargo build --release --locked && cp target/release/mam-points /mam-points

FROM scratch AS bin
COPY --from=build /mam-points /mam-points

FROM scratch
COPY --from=build /mam-points /mam-points
USER 65067:65067
EXPOSE 8080
ENTRYPOINT ["/mam-points"]
CMD ["serve"]
