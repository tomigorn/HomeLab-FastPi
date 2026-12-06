FROM rust:1.100-alpine@sha256:18f976945a72e7862f00f6aa3b3c96e4abb0db4316dbb098498b0eb1b936c915 AS build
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
