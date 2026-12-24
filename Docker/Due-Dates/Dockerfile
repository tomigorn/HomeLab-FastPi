# Static musl binary on scratch; cargo test gates every build.
# Targets: bin (the binary for /usr/local/bin/due-dates on the host), default = the page image.
FROM rust:1-alpine@sha256:1906bb6dd3d6de828a5b0707f06fb35c1f1de4e79c3bceb0193df54e7caa6d32 AS build
RUN apk add --no-cache musl-dev
ARG CARGO_BUILD_JOBS=2
ENV CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS} CARGO_TERM_COLOR=never
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src src
COPY due-dates.example.toml ./
COPY tests/fixtures tests/fixtures
RUN --mount=type=cache,target=/usr/local/cargo/registry,id=due-dates-registry \
    --mount=type=cache,target=/src/target,id=due-dates-target \
    cargo test --release --locked && cargo build --release --locked && cp target/release/due-dates /due-dates

FROM scratch AS bin
COPY --from=build /due-dates /due-dates

FROM scratch
COPY --from=build /due-dates /due-dates
USER 65064:65064
EXPOSE 8080
ENTRYPOINT ["/due-dates"]
CMD ["serve"]
