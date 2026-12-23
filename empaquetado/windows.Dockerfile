# Arma la ventana para Windows desde Linux. cargo-xwin baja el SDK y las bibliotecas de C de Microsoft: usarlo es aceptar su licencia
# (https://go.microsoft.com/fwlink/?LinkId=2086102).
FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl git gcc libc6-dev clang lld llvm cmake ninja-build \
    && rm -rf /var/lib/apt/lists/*
ARG RUST
ENV RUSTUP_HOME=/opt/rustup PATH=/opt/cargo/bin:$PATH
RUN curl -fsSL https://sh.rustup.rs | CARGO_HOME=/opt/cargo sh -s -- -y --no-modify-path --profile minimal --default-toolchain "$RUST" \
      --target x86_64-pc-windows-msvc \
    && CARGO_HOME=/opt/cargo cargo install --locked cargo-xwin
