FROM rust:1.100-alpine@sha256:1906bb6dd3d6de828a5b0707f06fb35c1f1de4e79c3bceb0193df54e7caa6d32 AS build
ENV CARGO_BUILD_JOBS=2
WORKDIR /src
COPY Cargo.toml Cargo.lock* ./
COPY src ./src
RUN if [ -f Cargo.lock ]; then cargo build --release --locked; else cargo build --release; fi \
 && cargo test --release

FROM scratch
COPY --from=build /src/target/release/answer-inbox /answer-inbox
USER 65003:65003
ENTRYPOINT ["/answer-inbox"]
