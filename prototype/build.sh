#!/bin/bash
# Build the browser package into pkg/. Needs Rust with wasm32-unknown-unknown, clang, wasm-bindgen-cli 0.2.130, curl and patch.
set -e; cd "$(dirname "$0")"
for p in patches/*.patch; do
  c=$(basename "$p" .patch); n=${c%%-[0-9]*}
  [ -d "vendor/$n" ] && continue
  mkdir -p vendor; curl -fsSL "https://static.crates.io/crates/$n/$c.crate" | tar xz -C vendor
  mv "vendor/$c" "vendor/$n"; patch -s -p1 -d "vendor/$n" < <(sed "s#^\(---\|+++\) [ab]/$n/#\1 a/#" "$p")
done
(cd web && cargo build --release --locked --target wasm32-unknown-unknown)
wasm-bindgen --target web --out-dir pkg "web/target/wasm32-unknown-unknown/release/web.wasm"
