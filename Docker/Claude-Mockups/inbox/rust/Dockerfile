FROM rust:1.100-alpine@sha256:68c96a48cf7f805dc474b7f73379b03b79753d9894bf35d2fbdfa5c59b06e8b0 AS build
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
