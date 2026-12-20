FROM debian:trixie-slim@sha256:faa19aad47c2bab02ff384beff2e98af8a452d6a089015a639b502e123d48979
RUN apt-get update \
 && apt-get -y upgrade \
 && apt-get install -y --no-install-recommends tang=15-2 \
 && rm -rf /var/lib/apt/lists/*
USER 65071:65071
ENTRYPOINT ["/usr/libexec/tangd"]
