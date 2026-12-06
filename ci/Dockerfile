# The image of the Linux CI jobs (.forgejo/workflows): everything they used to install on
# each run. Ubuntu 22.04 is the oldest release the .deb supports (scripts/package-linux.sh).
# Built by .forgejo/workflows/ci-image.yml and pushed as
# <forgejo-host>/lulu300/formwork-ci:<rust version>-<n>; the workflows name that tag.
FROM ubuntu:22.04

# The Rust that rust-toolchain.toml pins.
ARG RUST_VERSION
ARG NODE_VERSION=20.18.1

ENV DEBIAN_FRONTEND=noninteractive \
    RUSTUP_HOME=/usr/local/rustup \
    CARGO_HOME=/usr/local/cargo \
    PATH=/usr/local/cargo/bin:/usr/local/node/bin:$PATH

# Build tools and Tauri dependencies (package-linux.sh), git for the checkout, LibreOffice
# for the PDF and DOCX checks, and the XML tools for the schema check.
RUN apt-get update -q \
    && apt-get install -y -q --no-install-recommends \
        ca-certificates curl git sudo xz-utils build-essential pkg-config \
        libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libayatana-appindicator3-dev \
        libssl-dev patchelf file \
        libreoffice-writer-nogui libxml2-utils xsltproc unzip \
    && rm -rf /var/lib/apt/lists/*

# Node, for the app and for the JavaScript actions of the workflows.
RUN curl --proto '=https' --tlsv1.2 -sSfL \
        "https://nodejs.org/dist/v${NODE_VERSION}/node-v${NODE_VERSION}-linux-x64.tar.xz" \
    | tar -xJ -C /usr/local --transform "s|^node-v${NODE_VERSION}-linux-x64|node|"

# The pinned Rust, plus 1.95 for the `msrv` job.
RUN test -n "$RUST_VERSION" \
    && curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
        | sh -s -- -y --profile minimal --default-toolchain "$RUST_VERSION" \
            --component rustfmt --component clippy \
    && rustup toolchain install 1.95 --profile minimal
