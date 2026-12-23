# Builds the ddayos program for Linux (static) and Windows in a rust:1-bookworm container. /src host sources, /out results, /t cache volume.
set -e; export DEBIAN_FRONTEND=noninteractive CARGO_HOME=/t/cargo CARGO_TARGET_DIR=/t/target
apt-get update -qq; apt-get install -y -qq --no-install-recommends musl-tools gcc-mingw-w64-x86-64 >/dev/null
rustup target add x86_64-unknown-linux-musl x86_64-pc-windows-gnu; cp -r /src /build; cd /build
[ -z "$TESTS" ] || cargo test --release --locked
cargo build --release --locked --target x86_64-unknown-linux-musl; mkdir -p /out/linux-x64; cp $CARGO_TARGET_DIR/x86_64-unknown-linux-musl/release/ddayos /out/linux-x64/
cargo build --release --locked --target x86_64-pc-windows-gnu; mkdir -p /out/win-x64; cp $CARGO_TARGET_DIR/x86_64-pc-windows-gnu/release/ddayos.exe /out/win-x64/; ls -l /out/*
