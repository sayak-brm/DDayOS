# Runs in rust:1-bookworm. Cross-builds for macOS with zig. No Mac here: the results are UNTESTED.
set -e; export CARGO_HOME=/t/cargo CARGO_TARGET_DIR=/t/target-mac
apt-get update -qq; apt-get install -y -qq --no-install-recommends python3-venv >/dev/null; python3 -m venv /v; /v/bin/pip install -q ziglang cargo-zigbuild; export PATH=/v/bin:$PATH
rustup target add aarch64-apple-darwin x86_64-apple-darwin; cp -r /src /build; cd /build
for t in aarch64:arm64 x86_64:x64; do cargo zigbuild --release --locked --target ${t%:*}-apple-darwin; mkdir -p /out/mac-${t#*:}; cp $CARGO_TARGET_DIR/${t%:*}-apple-darwin/release/ddayos /out/mac-${t#*:}/; done; ls -l /out/mac-*
