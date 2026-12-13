#!/usr/bin/env bash
# **The windowed client in a net game, seen working without the owner**
# (ADR 0114, step 4): a loopback `mercs-server`, the windowed `mercs-client`
# connecting first (slot 0) and flying a recorded flight through the network
# path (`--net-flight`: the flight's actions and orders stamped on the server
# clock's ticks, sent, predicted and reconciled as the devices' would be),
# its legs turned toward the nearest other Mech drawn (`--net-seek`) so
# the frames show one, then `mercs-bot`s flying recorded flights of their
# own in the other slots.
# The client's window frames are written by MERCS_WINDOW_SHOT to
# `<out>/frames`; each process's log is beside them.
#
#   net-client-selftest.sh <out-dir> [server args...]
#       default server args: --scene bet1scn1 --pilots 4 --regeneration
#
# Environment: MERCS_PRJ (the archive, required); R (the release binaries,
# default the lane's target dir); CLIENT_FLIGHT, SECONDS_IN (40), BOTS (3),
# SHOTS (MERCS_WINDOW_SHOT's `<first>,<count>,<every>`, default 300,10,240),
# CLIENT_EXTRA, SERVER_EXTRA and BOT_EXTRA (more arguments for each; e.g.
# CLIENT_EXTRA="--net-lock 3" locks the nearest enemy every 3 s,
# BOT_EXTRA="--eject 15" has every bot eject 15 s in, so the client sees a
# wreck), BOTS_FIRST (how many of the bots connect before the client, so it
# takes a later slot; default 0).
#
# **Binds only 127.0.0.1** (an ephemeral port, no discovery): a listener on
# a wildcard or LAN address raises the firewall's prompt on this PC. Run it
# under `with-lock.sh gpu`: the client opens a window on the GPU.
set -u
OUT=${1:?out dir}; shift
SERVER_ARGS=${*:-"--scene bet1scn1 --pilots 4 --regeneration"}
R=${R:-target/release}
HERE=$(cd "$(dirname "$0")" && pwd)
F=$HERE/standard-run
CLIENT_FLIGHT=${CLIENT_FLIGHT:-$F/bet1scn1-enhanced.flight.json}
SECONDS_IN=${SECONDS_IN:-40}
BOTS=${BOTS:-3}
SHOTS=${SHOTS:-300,10,240}
: "${MERCS_PRJ:?set MERCS_PRJ to the archive}"
export MERCS_PRJ
rm -rf "$OUT"; mkdir -p "$OUT/frames"
cd "$OUT" || exit 2

# shellcheck disable=SC2086
"$R/mercs-server.exe" $SERVER_ARGS --bind 127.0.0.1 --port 0 --discovery-port 0 \
  --seconds $((SECONDS_IN + 90)) --name client-selftest ${SERVER_EXTRA:-} > server.log 2>&1 &
SERVER=$!
ADDR=
for _ in $(seq 1 1200); do
  ADDR=$(grep -o "listening on [0-9.:]*" server.log 2>/dev/null | head -1 | awk '{print $3}')
  [ -n "$ADDR" ] && break
  sleep 0.1
done
[ -n "$ADDR" ] || { echo "no server address"; cat server.log; kill $SERVER; exit 1; }
echo "server at $ADDR"

FLIGHTS=(bet1scn1-classic-rules bet1scn1-classic enhanced classic-rules lut4scn1-enhanced)
BOTPIDS=()
# shellcheck disable=SC2086
bot() { # $1 = the bot's number
  "$R/mercs-bot.exe" --server "$ADDR" --flight "$F/${FLIGHTS[$((($1 - 1) % 5))]}.flight.json" \
    --seconds $((SECONDS_IN + 30)) --name "Bot$1" --predict --regenerate ${BOT_EXTRA:-} > "bot$1.log" 2>&1 &
  BOTPIDS+=($!)
  for _ in $(seq 1 300); do
    grep -q "welcomed" "bot$1.log" 2>/dev/null && break
    sleep 0.1
  done
}
FIRST=${BOTS_FIRST:-0}
for b in $(seq 1 "$FIRST"); do bot "$b"; done
# shellcheck disable=SC2086
MERCS_WINDOW_SHOT=$SHOTS MERCS_RENDER_OUT="$OUT/frames" \
  "$R/mercs-client.exe" --connect "$ADDR" --name Client \
  --net-flight "$CLIENT_FLIGHT" --net-seek --net-seconds "$SECONDS_IN" --net-regenerate \
  ${CLIENT_EXTRA:-} > client.log 2>&1 &
CLIENT=$!
for _ in $(seq 1 1200); do
  grep -q "net: welcomed" client.log 2>/dev/null && break
  sleep 0.1
done
sleep 1
for b in $(seq $((FIRST + 1)) "$BOTS"); do
  bot "$b"
  sleep 1
done
wait $CLIENT
echo "client exit $?"
for p in "${BOTPIDS[@]}"; do wait "$p"; done
kill $SERVER 2>/dev/null; wait $SERVER 2>/dev/null
echo "frames: $(ls "$OUT/frames" | wc -l) in $OUT/frames"
grep -c "^net: correction" client.log | sed 's/^/client corrections: /'
grep "^net: left" client.log
