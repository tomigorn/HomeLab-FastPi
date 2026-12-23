# Build context: the project folder (Docker/M4b-Auto-Merge).
FROM rust:1-alpine@sha256:1906bb6dd3d6de828a5b0707f06fb35c1f1de4e79c3bceb0193df54e7caa6d32 AS build
RUN apk add --no-cache musl-dev
WORKDIR /src
COPY rust/Cargo.toml rust/Cargo.lock* ./
COPY rust/src ./src
ENV CARGO_BUILD_JOBS=2
RUN cargo test --release --locked && cargo build --release --locked && cp target/release/m4b-auto-merge /m4b-auto-merge

FROM rust:1-alpine@sha256:1906bb6dd3d6de828a5b0707f06fb35c1f1de4e79c3bceb0193df54e7caa6d32 AS lock
WORKDIR /src
COPY rust/Cargo.toml ./
COPY rust/src ./src
RUN cargo generate-lockfile

FROM scratch AS lockfile
COPY --from=lock /src/Cargo.lock /Cargo.lock

# The orchestrator this triggers (m4b-merge/orchestrate.py, mounted read-only) is Python and needs ssh, rsync and ffprobe, so the final stage keeps that runtime.
FROM python:3.12-alpine@sha256:3ed2b2d6f92e4b4fce1ae0ea0e6759f05799626387ec288962e947565ab7d3dc
RUN apk upgrade --no-cache && apk add --no-cache openssh-client rsync ffmpeg \
 && adduser -D -u 65018 merger
COPY --from=build /m4b-auto-merge /usr/local/bin/m4b-auto-merge
USER merger
ENTRYPOINT ["/usr/local/bin/m4b-auto-merge"]
