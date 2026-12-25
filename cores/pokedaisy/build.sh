#!/bin/sh
set -eu

armgba="385879ae336c489e75d1102292a0dd2324407d1f"
zlib="51b7f2abdade71cd9bb0e7a373ef2610ec6f9daf"
device_cflags="-mcpu=cortex-a53"

usage() {
	echo "usage: $0 stamp COMMIT | fetch COMMIT SRCDIR | build COMMIT SRCDIR WORKDIR OUT | android-stamp COMMIT | build-android COMMIT SRCDIR WORKDIR OUT" >&2
	exit 2
}

sakura_url() { echo "https://github.com/slot-cfw/sakura/archive/$1.tar.gz"; }
armgba_url="https://github.com/ratherDashing/armGBA/archive/$armgba.tar.gz"
zlib_url="https://github.com/madler/zlib/archive/$zlib.tar.gz"

sources() {
	echo "commit=$1"
	echo "source=$(sakura_url "$1")"
	echo "source=$armgba_url"
	echo "source=$zlib_url"
}

stamp() {
	sources "$1"
	echo "recipe=cmake libretro/armgba Release"
	echo "device_cflags=$device_cflags"
}

android_stamp() {
	sources "$1"
	echo "recipe=cmake libretro/armgba Release android.toolchain.cmake ANDROID_ABI=arm64-v8a ANDROID_PLATFORM=android-31 stripped"
}

fetch() {
	rm -rf "$2"
	mkdir -p "$2"
	curl -fsSL -o "$2/sakura.tar.gz" "$(sakura_url "$1")"
	curl -fsSL -o "$2/armgba.tar.gz" "$armgba_url"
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
	unpack "$srcdir/zlib.tar.gz" "$src/third_party/zlib"
}

build_android() {
	commit="$1" srcdir="$2" work="$3" out="$4"
	prepare "$srcdir" "$work"

	cmake -S "$src/libretro/armgba" -B "$work/build" \
		-DCMAKE_TOOLCHAIN_FILE="$ANDROID_NDK/build/cmake/android.toolchain.cmake" \
		-DANDROID_ABI=arm64-v8a -DANDROID_PLATFORM=android-31 \
		-DCMAKE_BUILD_TYPE=Release -DCMAKE_DISABLE_FIND_PACKAGE_ZLIB=ON
	cmake --build "$work/build" --target pokedaisy_gba_libretro -j"$(getconf _NPROCESSORS_ONLN)"

	mkdir -p "$(dirname "$out")"
	"$ANDROID_NDK"/toolchains/llvm/prebuilt/*/bin/llvm-strip --strip-unneeded \
		-o "$out" "$work/build/pokedaisy_gba_libretro.so"
	android_stamp "$commit" >"$out.meta"
}

build() {
	commit="$1" srcdir="$2" work="$3" out="$4"

	if ! command -v cmake >/dev/null 2>&1; then
		sed -i /bullseye-security/d /etc/apt/sources.list
		apt-get update -qq
		DEBIAN_FRONTEND=noninteractive apt-get install -y -qq cmake >/dev/null
	fi

	prepare "$srcdir" "$work"

	cmake -S "$src/libretro/armgba" -B "$work/build" \
		-DCMAKE_BUILD_TYPE=Release \
		-DCMAKE_DISABLE_FIND_PACKAGE_ZLIB=ON \
		-DCMAKE_C_FLAGS="$device_cflags" -DCMAKE_CXX_FLAGS="$device_cflags"
	cmake --build "$work/build" --target pokedaisy_gba_libretro -j"$(getconf _NPROCESSORS_ONLN)"

	mkdir -p "$(dirname "$out")"
	cp "$work/build/pokedaisy_gba_libretro.so" "$out"
	stamp "$commit" >"$out.meta"
}

case "${1:-}" in
stamp) [ $# -eq 2 ] || usage; stamp "$2" ;;
fetch) [ $# -eq 3 ] || usage; fetch "$2" "$3" ;;
build) [ $# -eq 5 ] || usage; build "$2" "$3" "$4" "$5" ;;
android-stamp) [ $# -eq 2 ] || usage; android_stamp "$2" ;;
build-android) [ $# -eq 5 ] || usage; build_android "$2" "$3" "$4" "$5" ;;
*) usage ;;
esac
