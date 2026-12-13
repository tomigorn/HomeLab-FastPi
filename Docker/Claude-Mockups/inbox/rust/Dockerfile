FROM rust:1.100-alpine@sha256:2f8c15e04967a212aa08ed42123f793030e0db65b3d5da840b54cc48ef4bd51b AS build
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
