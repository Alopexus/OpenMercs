#!/bin/sh
# sheets.sh <run dir>: thumbnails and 16-up contact sheets of its captures.
O=$1; P=$(dirname "$0"); mkdir -p $O/thumb
for f in $O/screen/*.jpg; do n=$(basename $f .jpg | sed 's/^s0*//'); [ -z "$n" ] && n=0; sips -s format bmp -z 250 400 $f --out $O/thumb/s$(printf %02d $n).bmp >/dev/null; done
for a in 0 16 32 48 64; do python3 -I $P/sheet.py $O/thumb $a $((a+15)) $O/sheet-$a.bmp 2>/dev/null && sips -s format jpeg $O/sheet-$a.bmp --out $O/sheet-$a.jpg >/dev/null; done
