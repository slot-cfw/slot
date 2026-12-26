#!/bin/sh
set -eu

armgba="385879ae336c489e75d1102292a0dd2324407d1f"
mgba="26b7884bc25a5933960f3cdcd98bac1ae14d42e2"
zlib="51b7f2abdade71cd9bb0e7a373ef2610ec6f9daf"
device_cflags="-mcpu=cortex-a53"

usage() {
	echo "usage: $0 stamp COMMIT | fetch COMMIT SRCDIR | build COMMIT SRCDIR WORKDIR GBA_OUT GBC_OUT | android-stamp COMMIT | build-android COMMIT SRCDIR WORKDIR GBA_OUT GBC_OUT" >&2
	exit 2
}

sakura_url() { echo "https://github.com/slot-cfw/sakura/archive/$1.tar.gz"; }
armgba_url="https://github.com/ratherDashing/armGBA/archive/$armgba.tar.gz"
mgba_url="https://github.com/mgba-emu/mgba/archive/$mgba.tar.gz"
zlib_url="https://github.com/madler/zlib/archive/$zlib.tar.gz"

sources() {
	echo "commit=$1"
	echo "source=$(sakura_url "$1")"
	echo "source=$armgba_url"
	echo "source=$mgba_url"
	echo "source=$zlib_url"
}

stamp() {
	sources "$1"
	echo "recipe=cmake libretro/armgba libretro Release"
	echo "device_cflags=$device_cflags"
}

android_stamp() {
	sources "$1"
	echo "recipe=cmake libretro/armgba libretro Release android.toolchain.cmake ANDROID_ABI=arm64-v8a ANDROID_PLATFORM=android-31 stripped"
}

fetch() {
	rm -rf "$2"
	mkdir -p "$2"
	curl -fsSL -o "$2/sakura.tar.gz" "$(sakura_url "$1")"
	curl -fsSL -o "$2/armgba.tar.gz" "$armgba_url"
	curl -fsSL -o "$2/mgba.tar.gz" "$mgba_url"
	curl -fsSL -o "$2/zlib.tar.gz" "$zlib_url"
}

unpack() {
	rm -rf "$2"
	mkdir -p "$2"
	tar -xzf "$1" -C "$2" --strip-components=1
}

prepare() {
	srcdir="$1" work="$2"
	src="$work/pokedaisy"
	rm -rf "$work"
	unpack "$srcdir/sakura.tar.gz" "$src"
	unpack "$srcdir/armgba.tar.gz" "$src/third_party/armgba"
	unpack "$srcdir/mgba.tar.gz" "$src/third_party/mgba"
	unpack "$srcdir/zlib.tar.gz" "$src/third_party/zlib"
}

android_core() {
	cmake -S "$1" -B "$work/$2" \
		-DCMAKE_TOOLCHAIN_FILE="$ANDROID_NDK/build/cmake/android.toolchain.cmake" \
		-DANDROID_ABI=arm64-v8a -DANDROID_PLATFORM=android-31 \
		-DCMAKE_BUILD_TYPE=Release -DCMAKE_DISABLE_FIND_PACKAGE_ZLIB=ON
	cmake --build "$work/$2" --target "$2" -j"$(getconf _NPROCESSORS_ONLN)"

	mkdir -p "$(dirname "$3")"
	"$ANDROID_NDK"/toolchains/llvm/prebuilt/*/bin/llvm-strip --strip-unneeded -o "$3" "$work/$2/$2.so"
	android_stamp "$commit" >"$3.meta"
}

device_core() {
	cmake -S "$1" -B "$work/$2" \
		-DCMAKE_BUILD_TYPE=Release \
		-DCMAKE_DISABLE_FIND_PACKAGE_ZLIB=ON \
		-DCMAKE_C_FLAGS="$device_cflags" -DCMAKE_CXX_FLAGS="$device_cflags"
	cmake --build "$work/$2" --target "$2" -j"$(getconf _NPROCESSORS_ONLN)"

	mkdir -p "$(dirname "$3")"
	cp "$work/$2/$2.so" "$3"
	stamp "$commit" >"$3.meta"
}

build_android() {
	commit="$1" srcdir="$2" work="$3"
	prepare "$srcdir" "$work"

	android_core "$src/libretro/armgba" pokedaisy_gba_libretro "$4"
	android_core "$src/libretro" pokedaisy_gbc_libretro "$5"
}

build() {
	commit="$1" srcdir="$2" work="$3"

	if ! command -v cmake >/dev/null 2>&1; then
		sed -i /bullseye-security/d /etc/apt/sources.list
		apt-get update -qq
		DEBIAN_FRONTEND=noninteractive apt-get install -y -qq cmake >/dev/null
	fi

	prepare "$srcdir" "$work"

	device_core "$src/libretro/armgba" pokedaisy_gba_libretro "$4"
	device_core "$src/libretro" pokedaisy_gbc_libretro "$5"
}

case "${1:-}" in
stamp) [ $# -eq 2 ] || usage; stamp "$2" ;;
fetch) [ $# -eq 3 ] || usage; fetch "$2" "$3" ;;
build) [ $# -eq 6 ] || usage; build "$2" "$3" "$4" "$5" "$6" ;;
android-stamp) [ $# -eq 2 ] || usage; android_stamp "$2" ;;
build-android) [ $# -eq 6 ] || usage; build_android "$2" "$3" "$4" "$5" "$6" ;;
*) usage ;;
esac
