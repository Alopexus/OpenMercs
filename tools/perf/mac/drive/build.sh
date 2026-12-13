#!/bin/sh
# build.sh: the mouse mover and the key and click poster, compiled once into
# bin/ beside this script (swiftc, from the Xcode command line tools).
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$here/bin"
for tool in mover keys; do
  if [ ! -x "$here/bin/$tool" ] || [ "$here/$tool.swift" -nt "$here/bin/$tool" ]; then
    swiftc -O "$here/$tool.swift" -o "$here/bin/$tool" || exit 1
  fi
done
