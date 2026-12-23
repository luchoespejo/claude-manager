# Arma el servidor y la ventana para Linux. Ubuntu 22.04 a propósito: un programa compilado con una glibc vieja anda en los sistemas más
# nuevos, y al revés no.
FROM ubuntu:22.04
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl git gcc g++ make cmake pkg-config \
      libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libfontconfig-dev libfreetype-dev \
    && rm -rf /var/lib/apt/lists/*
COPY --from=golang:1.25-bookworm /usr/local/go /usr/local/go
ARG RUST
ENV RUSTUP_HOME=/opt/rustup PATH=/opt/cargo/bin:/usr/local/go/bin:$PATH
RUN curl -fsSL https://sh.rustup.rs | CARGO_HOME=/opt/cargo sh -s -- -y --no-modify-path --profile minimal --default-toolchain "$RUST"
