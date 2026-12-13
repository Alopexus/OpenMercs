#!/usr/bin/env bash
# The flight build's seat check (wr10 netstamp): from a build folder's three programs alone, a game on the
# loopback seats a pilot.  Exit 0 only if the three programs carry the same build id and a bot (and, with
# --client, the build's own client) is seated by the folder's own server.  Exit 1 names what failed.
#
#   seat-check.sh <build folder> [--client] [--expect <commit>] [--no-ids] [--prj <MW2.PRJ>] [--out <folder>]
#   (--no-ids skips step 1, to see the handshake itself refuse a client that differs.)
#
#   1. The ids: mercs-client.exe, mercs-server.exe and mercs-bot.exe each say "openmercs <version> <commit>"
#      (mercs_net::BUILD, what the handshake compares).  Three different ids is the fault of 2026-12-09 (a
#      server and a bot a build behind the client): the line says which.  --expect <commit> (a sha of any
#      length) also wants the id to be that commit, not the same stale one in all three.
#   2. The server (loopback, discovery off, a port of its own) and a bot seated by it: the bot's line says
#      "flew slot N" and the server's log says it joined.  Not run if step 1 failed (the refusal is known).
#   3. With --client: the build's client joins the same server (--net-seconds 4, headless of input: both
#      controller levers off), under the gpu lock, and the server's log must say it joined.
#
# MERCS_JOYSTICKS=off and MERCS_PAD=off are set for every program.  Only the server this script started is
# stopped, by the pid it was started with.  Needs python and the archive (MW2.PRJ).
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
# MERCS_GPU_LOCK: an optional wrapper run as `<lock> gpu -- <command>` (a GPU lock); unset runs directly.
LOCK=${MERCS_GPU_LOCK:-}
build=""; client=0; expect=""; out=""; ids=1
prj=${MERCS_PRJ:-}
while [ $# -gt 0 ]; do
  case "$1" in
    --client) client=1 ;;
    --no-ids) ids=0 ;;   # skip step 1: to see the handshake itself refuse
    --expect) expect=${2:?--expect needs a commit}; shift ;;
    --prj) prj=${2:?--prj needs a path}; shift ;;
    --out) out=${2:?--out needs a folder}; shift ;;
    -*) echo "seat-check: unknown option $1" >&2; exit 2 ;;
    *) build=$1 ;;
  esac
  shift
done
[ -n "$build" ] || { echo "usage: seat-check.sh <build folder> [--client] [--expect <commit>] [--no-ids] [--prj <MW2.PRJ>] [--out <folder>]" >&2; exit 2; }
[ -n "$prj" ] || { echo "seat-check: name the archive with --prj or MERCS_PRJ" >&2; exit 2; }
build=$(cygpath -u "$build"); prj=$(cygpath -w "$prj")
for exe in mercs-client mercs-server mercs-bot; do
  [ -f "$build/$exe.exe" ] || { echo "seat-check: FAIL: $build has no $exe.exe"; exit 1; }
done
[ -f "$(cygpath -u "$prj")" ] || { echo "seat-check: FAIL: no archive at $prj"; exit 1; }
[ -n "$out" ] || out=$(mktemp -d "${TMPDIR:-/tmp}/seat-check.XXXXXX")
mkdir -p "$out"; echo "seat-check: $(cygpath -w "$build"), logs in $(cygpath -w "$out")"

# 1. the ids
python -I "$HERE/stamps.py" "client=$build/mercs-client.exe" "server=$build/mercs-server.exe" "bot=$build/mercs-bot.exe" > "$out/stamps.txt"
same=$?
cat "$out/stamps.txt" | sed 's/^/  /'
if [ $same -ne 0 ] && [ $ids -eq 1 ]; then
  echo "seat-check: FAIL: the three programs do not carry one build id; the server refuses a client that differs (\"The server runs a different build of the game; both must match\")"
  exit 1
fi
id=$(awk '$1=="client" {print $NF}' "$out/stamps.txt" | sed 's/-dirty$//')
if [ -n "$expect" ] && [ $ids -eq 1 ]; then
  want=$(printf '%s' "$expect" | cut -c1-10)
  case "$id" in
    "$want"*|"$(printf '%s' "$expect" | cut -c1-${#id})") ;;
    *) echo "seat-check: FAIL: the programs agree on $id, but $expect was wanted"; exit 1 ;;
  esac
fi

# 2. a server and a bot
port=$((47200 + RANDOM % 90))
export MERCS_JOYSTICKS=off MERCS_PAD=off
cd "$build" || exit 1
./mercs-server.exe --prj "$prj" --scene bet1scn1 --pilots 2 --rules enhanced --bind 127.0.0.1 --port "$port" \
  --discovery-port 0 --seconds $([ $client -eq 1 ] && echo 400 || echo 90) --name seat-check --log "$(cygpath -w "$out/server.log")" > "$out/server.out" 2>&1 &
server=$!
stop() { kill "$server" 2>/dev/null; sleep 1; kill -9 "$server" 2>/dev/null; true; }
trap stop EXIT
for _ in $(seq 1 60); do
  grep -q "listening on" "$out/server.log" 2>/dev/null && break
  kill -0 "$server" 2>/dev/null || { echo "seat-check: FAIL: the server ended at its start"; tail -n 5 "$out/server.out"; exit 1; }
  sleep 1
done
grep -q "listening on" "$out/server.log" 2>/dev/null || { echo "seat-check: FAIL: the server never listened"; exit 1; }
echo "  server: $(grep -m1 'mercs-server: build' "$out/server.log" | sed 's/^[^ ]* [^ ]* //')"
./mercs-bot.exe --server "127.0.0.1:$port" --prj "$prj" --seconds 4 --name SeatBot --predict > "$out/bot.out" 2>&1
bot=$?
if [ $bot -ne 0 ] || grep -q "^mercs-bot: .* refused: " "$out/bot.out" || ! grep -q "SeatBot .*slot" "$out/bot.out" \
   || ! grep -q "SeatBot joined as pilot" "$out/server.log"; then
  echo "seat-check: FAIL: the bot was not seated (exit $bot)"
  grep -h "^mercs-bot: .* refused: \|refused connection" "$out/bot.out" "$out/server.log" | head -n 3
  tail -n 3 "$out/bot.out"
  exit 1
fi
echo "  bot: $(grep -m1 'SeatBot' "$out/bot.out" | cut -c1-120)"

# 3. the build's own client
if [ $client -eq 1 ]; then
  ${LOCK:+"$LOCK" gpu --} ./mercs-client.exe --connect "127.0.0.1:$port" --name SeatClient --net-seconds 4 \
    > "$out/client.out" 2>&1
  c=$?
  if ! grep -q "SeatClient joined as pilot" "$out/server.log" || grep -q "refused to seat you" "$out/client.out"; then
    echo "seat-check: FAIL: the client was not seated (exit $c)"
    grep -h "refused to seat you\|refused connection" "$out/client.out" "$out/server.log" | head -n 3
    exit 1
  fi
  echo "  client: seated ($(grep -m1 'net: build' "$out/client.out"))"
fi
echo "seat-check: PASS: $id, the server seated the bot$([ $client -eq 1 ] && echo " and the client")"
exit 0
