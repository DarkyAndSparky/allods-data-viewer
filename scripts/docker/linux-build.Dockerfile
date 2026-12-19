# Build image for the Linux release: Rust, Node and the WebKitGTK 4.1 / GTK development packages.
# It holds tools only, no project files: the source is copied in at run time by
# scripts/local/build-linux-docker.ps1 (or .sh). Built on Debian 12 (bookworm), so the result runs on
# distributions with glibc 2.36 or newer (Debian 12, Ubuntu 22.04+, Fedora 37+, Arch).
ARG RUST_VERSION=1.100
ARG NODE_VERSION=26

FROM node:${NODE_VERSION}-bookworm-slim AS node

FROM rust:${RUST_VERSION}-bookworm
# deb.debian.org sometimes answers 503 for a package (it did on the first real run): retry each download and,
# if the install still fails, refresh the lists and try once more.
ARG APT_PACKAGES="build-essential pkg-config ca-certificates zip tar libwebkit2gtk-4.1-dev libgtk-3-dev libssl-dev libxdo-dev libayatana-appindicator3-dev librsvg2-dev"
RUN printf 'Acquire::Retries "10";\nAcquire::http::Timeout "60";\n' > /etc/apt/apt.conf.d/80-retries \
 && apt-get update \
 && { apt-get install -y --no-install-recommends ${APT_PACKAGES} \
      || { sleep 15 && apt-get update && apt-get install -y --no-install-recommends --fix-missing ${APT_PACKAGES}; }; } \
 && rm -rf /var/lib/apt/lists/*
# Node.js from the official image (the Rust image lives in /usr/local/cargo, so these paths are free).
COPY --from=node /usr/local/bin/node /usr/local/bin/node
COPY --from=node /usr/local/lib/node_modules /usr/local/lib/node_modules
RUN ln -s ../lib/node_modules/npm/bin/npm-cli.js /usr/local/bin/npm \
 && ln -s ../lib/node_modules/npm/bin/npx-cli.js /usr/local/bin/npx \
 && rustup component add rustfmt clippy \
 && node --version && npm --version && rustc --version
WORKDIR /work
