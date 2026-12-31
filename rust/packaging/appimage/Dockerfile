# syntax=docker/dockerfile:1
# Builds the AppImage, which runs on all common Linux distributions, without installing anything on your computer:
#
#   docker build --file packaging/appimage/Dockerfile --output packages .
#   ./packages/previewplusplus-x86_64.AppImage

# A program runs on systems that are as old as the one it was built on, or newer. This is the oldest
# Ubuntu that has the web view the app needs, and still gets its security updates.
FROM docker.io/library/ubuntu:22.04 AS tools
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        ca-certificates curl desktop-file-utils file gcc libc6-dev lld patchelf pkg-config squashfs-tools \
        libwebkit2gtk-4.1-dev dconf-gsettings-backend librsvg2-common \
        ibus-gtk3 fcitx5-frontend-gtk3 \
        gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-pulseaudio \
    && rm -rf /var/lib/apt/lists/*
ENV CARGO_HOME=/opt/cargo RUSTUP_HOME=/opt/rustup PATH=/opt/cargo/bin:$PATH
RUN curl --fail --silent --show-error --location --output /tmp/rustup-init \
        https://static.rust-lang.org/rustup/dist/x86_64-unknown-linux-gnu/rustup-init \
    && chmod +x /tmp/rustup-init \
    && /tmp/rustup-init -y --no-modify-path --profile minimal --target wasm32-unknown-unknown \
    && rm /tmp/rustup-init
# The beginning of every AppImage: it mounts the rest and starts it.
ADD --checksum=sha256:2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d --chmod=644 \
    https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64 /opt/runtime

FROM tools AS build
WORKDIR /source
COPY . .
ENV CARGO_TARGET_DIR=/cache/target
# Dated now, because Cargo would take older files for those it has already compiled.
RUN --mount=type=cache,target=/opt/cargo/registry \
    --mount=type=cache,target=/cache/target \
    find . -type f -exec touch {} + \
    && cargo xtask ui \
    && cargo build --release --locked --package cli --package desktop \
    && cargo xtask licenses > THIRD-PARTY-LICENSES.txt \
    && packaging/appimage/bundle.sh /cache/target/release /opt/runtime /packages

FROM scratch
COPY --from=build /packages/ /
