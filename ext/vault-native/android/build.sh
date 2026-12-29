#!/bin/sh
# Compiles src/ into libs/authenticator.jar, which nsh packages with the app
# (Cargo.toml, [package.metadata.nsh.android]). Run it after changing src/.
#
#   ./build.sh         needs ANDROID_HOME (platforms/android-35 or later) and a JDK
#   ./build.sh test    also reads QR codes in made-up camera pictures
#
# ANDROID_JAR names another android.jar to compile against.
set -eu
cd "$(dirname "$0")"
jar="${ANDROID_JAR:-$(ls "${ANDROID_HOME:?set ANDROID_HOME}"/platforms/android-*/android.jar | sort -V | tail -1)}"
zxing=libs/zxing-core-3.5.3.jar
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
javac --release 11 -Xlint:all,-deprecation,-options,-serial,-classfile -classpath "$jar:$zxing" -d "$out/classes" $(find src -name '*.java')
# The same sources make the same jar.
jar --create --file libs/authenticator.jar --date 2026-01-01T00:00:00Z -C "$out/classes" .
echo "libs/authenticator.jar"
if [ "${1:-}" = test ]; then
  javac --release 11 -classpath "$out/classes:$zxing" -d "$out/test" $(find test -name '*.java')
  java -classpath "$out/classes:$out/test:$zxing" io.github.qhsong1227.codecask.FramesTest
fi
