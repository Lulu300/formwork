# The image of the Linux CI jobs (.forgejo/workflows): everything they used to install on
# each run. Built by .forgejo/workflows/ci-image.yml for two Ubuntu releases and pushed as
# <REGISTRY_HOST>/lulu300/formwork-ci:<rust version>-<n>-<ubuntu version>; the workflows
# name the tags. 22.04 is the oldest release the .deb supports (scripts/package-linux.sh):
# the installer jobs use it. The test jobs use 24.04, the LibreOffice of the runner's
# default image: LibreOffice 7.3 of 22.04 cannot load the marks-output.docx fixture.
ARG UBUNTU_VERSION
FROM ubuntu:${UBUNTU_VERSION}

# The Rust that rust-toolchain.toml pins.
ARG RUST_VERSION
# Node 24 LTS: the app needs Node 22.12 or later (vite, vitest). The tarball is checked
# against the SHA-256 of nodejs.org's SHASUMS256.txt for that release.
ARG NODE_VERSION=24.22.3
ARG NODE_SHA256=4f2b175a6d53a5c617a80dba2676238a0688cef28c6da4eba35c7d844e66fcfb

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
RUN curl --proto '=https' --tlsv1.2 -sSfL -o /tmp/node.tar.xz \
        "https://nodejs.org/dist/v${NODE_VERSION}/node-v${NODE_VERSION}-linux-x64.tar.xz" \
    && echo "${NODE_SHA256}  /tmp/node.tar.xz" | sha256sum -c - \
    && tar -xJ -f /tmp/node.tar.xz -C /usr/local --transform "s|^node-v${NODE_VERSION}-linux-x64|node|" \
    && rm /tmp/node.tar.xz

# The pinned Rust, plus 1.95 for the `msrv` job.
RUN test -n "$RUST_VERSION" \
    && curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
        | sh -s -- -y --profile minimal --default-toolchain "$RUST_VERSION" \
            --component rustfmt --component clippy \
    && rustup toolchain install 1.95 --profile minimal
