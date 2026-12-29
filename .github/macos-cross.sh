#!/bin/bash
set -euo pipefail

root=$1
target=aarch64-apple-darwin
stubs=$(zig env | sed -n 's/.*\.lib_dir = "\(.*\)",.*/\1/p')/libc/darwin
linker=$(rustc --print sysroot)/lib/rustlib/$(rustc --print host-tuple)/bin/rust-lld

mkdir -p "$root/bin" "$root/sdk/usr/lib"
cp "$stubs/SDKSettings.json" "$root/sdk/"
cp "$stubs/libSystem.tbd" "$root/sdk/usr/lib/"
for name in c m; do ln -sf libSystem.tbd "$root/sdk/usr/lib/lib$name.tbd"; done
cat >"$root/sdk/usr/lib/libiconv.tbd" <<'TBD'
--- !tapi-tbd
tbd-version:     4
targets:         [ arm64-macos ]
install-name:    '/usr/lib/libiconv.2.dylib'
current-version: 7
compatibility-version: 7
exports:
  - targets:         [ arm64-macos ]
    symbols:         [ _iconv, _iconv_close, _iconv_open, _iconvctl ]
...
TBD
cat >"$root/bin/cc" <<'CC'
#!/bin/sh
for arg; do
    shift
    case "$arg" in
        --target=* | -mmacosx-version-min=*) ;;
        *) set -- "$@" "$arg" ;;
    esac
done
exec zig cc -target aarch64-macos.11.0 "$@" -UNDEBUG
CC
printf '#!/bin/sh\nexec zig ar "$@"\n' >"$root/bin/ar"
chmod +x "$root/bin/cc" "$root/bin/ar"

variable=$(echo "$target" | tr - _)
cat <<ENV
SDKROOT=$root/sdk
CC_$variable=$root/bin/cc
AR_$variable=$root/bin/ar
CARGO_TARGET_$(echo "$variable" | tr '[:lower:]' '[:upper:]')_LINKER=$linker
CARGO_TARGET_$(echo "$variable" | tr '[:lower:]' '[:upper:]')_RUSTFLAGS=-Clinker-flavor=ld64.lld
CARGO_PROFILE_DEV_STRIP=none
ENV
