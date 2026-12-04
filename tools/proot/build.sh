#!/bin/sh
# Build the pinned Termux PRoot fork and its loader for the full flavor.
set -eu

DRY_RUN=false
if [ "${1:-}" = "--dry-run" ]; then
    DRY_RUN=true
    shift
fi

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT_DIR=$(CDPATH= cd -- "$SCRIPT_DIR/../.." && pwd)
# shellcheck disable=SC1091
. "$ROOT_DIR/third_party/proot/pins.sh"

NDK_VERSION=$(sed -n 's/^tether.ndkVersion=//p' "$ROOT_DIR/android/gradle.properties")
if [ -z "$NDK_VERSION" ]; then
    echo "tether.ndkVersion is missing from android/gradle.properties" >&2
    exit 1
fi

if [ -n "${NDK:-}" ]; then
    NDK_DIR=$NDK
elif [ -n "${ANDROID_NDK_HOME:-}" ]; then
    NDK_DIR=$ANDROID_NDK_HOME
else
    SDK_DIR=${ANDROID_SDK_ROOT:-${ANDROID_HOME:-}}
    if [ -z "$SDK_DIR" ]; then
        case $(uname -s) in
            Darwin) SDK_DIR=${HOME}/Library/Android/sdk ;;
            *) SDK_DIR=${HOME}/Android/Sdk ;;
        esac
    fi
    NDK_DIR="$SDK_DIR/ndk/$NDK_VERSION"
fi

case $(uname -s) in
    Darwin) HOST_TAG=darwin-x86_64 ;;
    Linux) HOST_TAG=linux-x86_64 ;;
    *) echo "unsupported host: $(uname -s)" >&2; exit 1 ;;
esac

TOOLCHAIN="$NDK_DIR/toolchains/llvm/prebuilt/$HOST_TAG/bin"
AR="$TOOLCHAIN/llvm-ar"
STRIP="$TOOLCHAIN/llvm-strip"
OBJCOPY="$TOOLCHAIN/llvm-objcopy"
OBJDUMP="$TOOLCHAIN/llvm-objdump"
READELF="$TOOLCHAIN/llvm-readelf"

BUILD_DIR="$ROOT_DIR/build/proot"
OUTPUT_DIR=${OUT_DIR:-${1:-$BUILD_DIR}}
case "$OUTPUT_DIR" in
    /*) ;;
    *) OUTPUT_DIR="$ROOT_DIR/$OUTPUT_DIR" ;;
esac
TALLOC_CFLAGS='-D_GNU_SOURCE -D__STDC_WANT_LIB_EXT1__=1 -DHAVE_CONFIG_H -fPIC -O2'

print_dry_run() {
    abi=$1
    triple=$2
    abi_work="$BUILD_DIR/work/$abi"
    talloc_dir="$abi_work/talloc-$TALLOC_VERSION"
    talloc_build="$abi_work/talloc-build"
    proot_dir="$abi_work/proot"
    cc="$TOOLCHAIN/${triple}29-clang"
    echo "[$abi] $cc $TALLOC_CFLAGS -I$talloc_dir -c $talloc_dir/talloc.c -o $talloc_build/obj/talloc.o"
    echo "[$abi] $cc $TALLOC_CFLAGS -I$talloc_dir -c $ROOT_DIR/third_party/proot/talloc/memset_explicit.c -o $talloc_build/obj/memset_explicit.o"
    echo "[$abi] $AR rcs $talloc_build/lib/libtalloc.a $talloc_build/obj/talloc.o $talloc_build/obj/memset_explicit.o"
    echo "[$abi] make V=1 loader/loader (CC=$cc)"
    echo "[$abi] make V=1 proot (CC=$cc)"
    echo "[$abi] $STRIP $proot_dir/src/proot $proot_dir/src/loader/loader"
}

build_abi() {
    abi=$1
    triple=$2
    abi_work="$BUILD_DIR/work/$abi"
    tarball="$BUILD_DIR/work/talloc-$TALLOC_VERSION.tar.gz"
    proot_dir="$abi_work/proot"
    talloc_dir="$abi_work/talloc-$TALLOC_VERSION"
    talloc_build="$abi_work/talloc-build"
    cc="$TOOLCHAIN/${triple}29-clang"
    for tool in "$cc" "$AR" "$STRIP" "$OBJCOPY" "$OBJDUMP" "$READELF"; do
        if [ ! -x "$tool" ]; then
            echo "NDK tool is missing: $tool" >&2
            exit 1
        fi
    done

    rm -rf "$abi_work"
    mkdir -p "$abi_work" "$OUTPUT_DIR/$abi"
    git clone --no-tags "$PROOT_REPOSITORY" "$proot_dir"
    git -C "$proot_dir" checkout --detach "$PROOT_COMMIT"
    actual_commit=$(git -C "$proot_dir" rev-parse HEAD)
    if [ "$actual_commit" != "$PROOT_COMMIT" ]; then
        echo "PRoot checkout is not pinned to $PROOT_COMMIT" >&2
        exit 1
    fi
    if [ ! -f "$tarball" ]; then
        curl --fail --location --retry 3 --output "$tarball" "$TALLOC_URL"
        if command -v sha256sum >/dev/null 2>&1; then
            actual_sha256=$(sha256sum "$tarball" | awk '{print $1}')
        else
            actual_sha256=$(shasum -a 256 "$tarball" | awk '{print $1}')
        fi
        if [ "$actual_sha256" != "$TALLOC_SHA256" ]; then
            echo "talloc checksum mismatch" >&2
            exit 1
        fi
    fi
    tar -xzf "$tarball" -C "$abi_work"
    cp "$ROOT_DIR/third_party/proot/talloc/config.h" "$talloc_dir/config.h"
    mkdir -p "$talloc_build/include" "$talloc_build/lib" "$talloc_build/obj"
    cp "$talloc_dir/talloc.h" "$talloc_build/include/talloc.h"
    if [ -f "$talloc_dir/talloc_compat1.h" ]; then
        cp "$talloc_dir/talloc_compat1.h" "$talloc_build/include/talloc_compat1.h"
    fi
    "$cc" $TALLOC_CFLAGS "-fmacro-prefix-map=$talloc_dir/=" "-ffile-prefix-map=$talloc_dir/=" \
        -I"$talloc_dir" -I"$talloc_dir/lib/replace" -c "$talloc_dir/talloc.c" \
        -o "$talloc_build/obj/talloc.o"
    "$cc" $TALLOC_CFLAGS "-fmacro-prefix-map=$ROOT_DIR/=" "-ffile-prefix-map=$ROOT_DIR/=" \
        -I"$talloc_dir" -I"$talloc_dir/lib/replace" -c \
        "$ROOT_DIR/third_party/proot/talloc/memset_explicit.c" \
        -o "$talloc_build/obj/memset_explicit.o"
    "$AR" rcs "$talloc_build/lib/libtalloc.a" \
        "$talloc_build/obj/talloc.o" "$talloc_build/obj/memset_explicit.o"
    for patch in "$ROOT_DIR"/third_party/proot/patches/*.diff; do
        git -C "$proot_dir" apply "$patch"
    done
    export CC="$cc" STRIP OBJCOPY OBJDUMP PROOT_UNBUNDLE_LOADER=/nonexistent
    export CPPFLAGS="-I$talloc_build/include"
    export LDFLAGS="-L$talloc_build/lib -Wl,-z,max-page-size=16384 -Wl,-z,common-page-size=16384"
    export LOADER_LDFLAGS='-Wl,-z,max-page-size=16384 -Wl,-z,common-page-size=16384'
    cd "$proot_dir/src"
    make clean >/dev/null 2>&1 || true
    make V=1 loader/loader
    if [ "$(uname -s)" = "Darwin" ]; then
        start=$("$READELF" -s loader/loader | awk '$8 == "_start" {print $2; exit}')
        pokedata=$("$READELF" -s loader/loader | awk '$8 == "pokedata_workaround" {print $2; exit}')
        if [ -z "$start" ] || [ -z "$pokedata" ]; then
            echo "could not find loader symbols for loader-info.c" >&2
            exit 1
        fi
        offset=$((0x$pokedata - 0x$start))
        printf '%s\n' '#include <unistd.h>' \
            "const ssize_t offset_to_pokedata_workaround=$offset;" > loader/loader-info.c
    fi
    make V=1 proot
    "$STRIP" proot loader/loader
    cp proot "$OUTPUT_DIR/$abi/libproot.so"
    cp loader/loader "$OUTPUT_DIR/$abi/libproot-loader.so"
}

if [ "$DRY_RUN" = true ]; then
    print_dry_run arm64-v8a aarch64-linux-android
    print_dry_run x86_64 x86_64-linux-android
else
    rm -rf "$BUILD_DIR/work"
    mkdir -p "$BUILD_DIR/work" "$OUTPUT_DIR"
    build_abi arm64-v8a aarch64-linux-android
    build_abi x86_64 x86_64-linux-android
    echo "built PRoot libraries in $OUTPUT_DIR/{arm64-v8a,x86_64}"
fi
