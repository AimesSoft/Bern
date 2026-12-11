#!/bin/sh
# Rebuild the browser interpreter from the same sources as the native host.
set -eu
cd "$(dirname "$0")/../crates/bern-script"
q=vendor/quickjs-ng
zig cc -target wasm32-wasi -mexec-model=reactor -Oz -flto -DNDEBUG -DEMSCRIPTEN \
  -DBERN_AGENT_SANDBOX -D_GNU_SOURCE -I"$q" -Wl,--strip-all -Wl,--max-memory=83886080 \
  -Wl,--export=malloc -Wl,--export=free -Wl,--export=sandbox_start \
  -Wl,--export=sandbox_eval -Wl,--export=sandbox_result -Wl,--export=sandbox_reply \
  -Wl,--export=sandbox_poll src/sandbox_abi.c "$q/quickjs.c" "$q/libregexp.c" \
  "$q/libunicode.c" "$q/dtoa.c" -o src/sandbox.wasm
chmod 644 src/sandbox.wasm
