FROM debian:trixie-slim@sha256:8aa5a7bf5a1955bddbe7d74fcdd0b91ab30e74362a8b73af672b0481b35b44a0
RUN apt-get update \
 && apt-get -y upgrade \
 && apt-get install -y --no-install-recommends tang=15-2 \
 && rm -rf /var/lib/apt/lists/*
USER 65071:65071
ENTRYPOINT ["/usr/libexec/tangd"]
