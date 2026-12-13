#!/bin/sh
# hudcount.sh <dir of captures sNN.jpg> [first]: for each capture from `first`
# on, the compass bar's region (top centre) as dark (the HUD drawn) or bright
# (sky: no HUD); prints the string and the counts.
d=$1; first=${2:-0}; tmp=$(mktemp -d)
s=""; hud=0; none=0
for f in "$d"/s*.jpg; do
  n=$(basename "$f" .jpg | sed 's/^s0*//'); [ -z "$n" ] && n=0
  [ "$n" -lt "$first" ] && continue
  sips -c 120 1600 --cropOffset 25 880 "$f" --out "$tmp/c.jpg" >/dev/null 2>&1
  sips -s format bmp "$tmp/c.jpg" --out "$tmp/c.bmp" >/dev/null 2>&1
  m=$(python3 -I -c "
import struct,sys,numpy as np
b=open('$tmp/c.bmp','rb').read();o,=struct.unpack_from('<I',b,10);w,h=struct.unpack_from('<ii',b,18);bp,=struct.unpack_from('<H',b,28);k=bp//8;st=(w*k+3)&~3
a=np.frombuffer(b,np.uint8,st*abs(h),o).reshape(abs(h),st)[:,:w*k].reshape(abs(h),w,k)[...,:3].astype(float)
print(int(a.mean()))")
  if [ "$m" -lt 110 ]; then s="${s}H"; hud=$((hud+1)); else s="${s}."; none=$((none+1)); fi
done
echo "$s  HUD $hud, none $none"
rm -rf "$tmp"
