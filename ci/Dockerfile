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
# for the PDF and DOCX checks, Poppler to read and draw the pages of their PDFs, and the XML
# tools for the schema check.
RUN apt-get update -q \
    && apt-get install -y -q --no-install-recommends \
        ca-certificates curl git sudo xz-utils build-essential pkg-config \
        libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libayatana-appindicator3-dev \
        libssl-dev patchelf file \
        libreoffice-writer-nogui poppler-utils libxml2-utils xsltproc unzip \
    && rm -rf /var/lib/apt/lists/*

# Node, for the app and for the JavaScript actions of the workflows.
RUN curl --proto '=https' --tlsv1.2 -sSfL -o /tmp/node.tar.xz \
        "https://nodejs.org/dist/v${NODE_VERSION}/node-v${NODE_VERSION}-linux-x64.tar.xz" \
    && echo "${NODE_SHA256}  /tmp/node.tar.xz" | sha256sum -c - \
    && tar -xJ -f /tmp/node.tar.xz -C /usr/local --transform "s|^node-v${NODE_VERSION}-linux-x64|node|" \
    && rm /tmp/node.tar.xz

# The pinned Rust, plus 1.95 for the `msrv` job. rustup checks what it downloads.
ARG RUSTUP_VERSION=1.29.4
ARG RUSTUP_SHA256=dd881cd289f588cae10e098b675fe77e2dc66cba7246a2ef2381f33a0f363c13
RUN test -n "$RUST_VERSION" \
    && curl --proto '=https' --tlsv1.2 -sSfL -o /tmp/rustup-init \
        "https://static.rust-lang.org/rustup/archive/${RUSTUP_VERSION}/x86_64-unknown-linux-gnu/rustup-init" \
    && echo "${RUSTUP_SHA256}  /tmp/rustup-init" | sha256sum -c - \
    && chmod +x /tmp/rustup-init \
    && /tmp/rustup-init -y --profile minimal --default-toolchain "$RUST_VERSION" \
        --component rustfmt --component clippy \
    && rm /tmp/rustup-init \
    && rustup toolchain install 1.95 --profile minimal

# The tools of the `tooling`, `linux`, `app` and `dependencies` jobs. scripts/fw/checks.mjs and
# script-checks.mjs require these versions of ShellCheck, actionlint and cargo-shear.
ARG SHELLCHECK_VERSION=0.12.0
ARG SHELLCHECK_SHA256=11b3672390576d2dc9d7172d52d51a90f917100b07e0f840a1a96bcc6bc9294e
ARG ACTIONLINT_VERSION=1.7.12
ARG ACTIONLINT_SHA256=8aca8db96f1b94770f1b0d72b6dddcb1ebb8123cb3712530b08cc387b349a3d8
ARG CARGO_DENY_VERSION=0.20.2
ARG CARGO_DENY_SHA256=9f12ed4c49936e09b48bf862b595cde2fe64fcbd9d74dfacac6131ca824c8d5f
ARG CARGO_ABOUT_VERSION=0.9.3
ARG CARGO_ABOUT_SHA256=3ad1e94ea1e63d69d1961f4fb15ccbbe9575d906111f96d2cb4dce6df48f71b4
ARG CARGO_SHEAR_VERSION=1.14.1
ARG CARGO_SHEAR_SHA256=7b4cec5ec12e22717670721ace1edbd97a65cb9e08864466d292a3009bb85d1a
RUN set -eu; \
    install_tool() { \
        curl --proto '=https' --tlsv1.2 -sSfL -o /tmp/tool.tar.gz "https://github.com/$3"; \
        echo "$2  /tmp/tool.tar.gz" | sha256sum -c -; \
        tar -xz -f /tmp/tool.tar.gz -C /usr/local/bin --no-same-owner --transform 's|.*/||' "$4$1"; \
        rm /tmp/tool.tar.gz; \
    }; \
    install_tool shellcheck "$SHELLCHECK_SHA256" \
        "koalaman/shellcheck/releases/download/v${SHELLCHECK_VERSION}/shellcheck-v${SHELLCHECK_VERSION}.linux.x86_64.tar.gz" \
        "shellcheck-v${SHELLCHECK_VERSION}/"; \
    install_tool actionlint "$ACTIONLINT_SHA256" \
        "rhysd/actionlint/releases/download/v${ACTIONLINT_VERSION}/actionlint_${ACTIONLINT_VERSION}_linux_amd64.tar.gz" ""; \
    install_tool cargo-deny "$CARGO_DENY_SHA256" \
        "EmbarkStudios/cargo-deny/releases/download/${CARGO_DENY_VERSION}/cargo-deny-${CARGO_DENY_VERSION}-x86_64-unknown-linux-musl.tar.gz" \
        "cargo-deny-${CARGO_DENY_VERSION}-x86_64-unknown-linux-musl/"; \
    install_tool cargo-about "$CARGO_ABOUT_SHA256" \
        "EmbarkStudios/cargo-about/releases/download/${CARGO_ABOUT_VERSION}/cargo-about-${CARGO_ABOUT_VERSION}-x86_64-unknown-linux-musl.tar.gz" \
        "cargo-about-${CARGO_ABOUT_VERSION}-x86_64-unknown-linux-musl/"; \
    install_tool cargo-shear "$CARGO_SHEAR_SHA256" \
        "Boshen/cargo-shear/releases/download/v${CARGO_SHEAR_VERSION}/cargo-shear-x86_64-unknown-linux-musl.tar.gz" ""

# The ECMA-376 Transitional schemas, as scripts/schema-check.sh downloads them elsewhere.
# The `linux` job names this folder in FORMWORK_ECMA_376.
ARG ECMA_376_URL=https://ecma-international.org/wp-content/uploads/ECMA-376-4_5th_edition_december_2016.zip
ARG ECMA_376_SHA256=bd25da1109f73762356596918bf5ff8b74a1331642dba5f1c1d1dfc6bed34ecd
RUN curl --proto '=https' --tlsv1.2 -sSfL -o /tmp/ecma-376.zip "$ECMA_376_URL" \
    && echo "${ECMA_376_SHA256}  /tmp/ecma-376.zip" | sha256sum -c - \
    && unzip -q /tmp/ecma-376.zip OfficeOpenXML-XMLSchema-Transitional.zip -d /tmp \
    && unzip -q /tmp/OfficeOpenXML-XMLSchema-Transitional.zip -d /usr/local/share/ecma-376 \
    && rm /tmp/ecma-376.zip /tmp/OfficeOpenXML-XMLSchema-Transitional.zip \
    && test -f /usr/local/share/ecma-376/wml.xsd
