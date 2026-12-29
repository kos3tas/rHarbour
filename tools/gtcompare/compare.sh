#!/bin/bash
# Compares a program under xHarbour and rHarbour.
#
#   compare.sh trm program.prg 'keys'   screens with GTTRM / TRM (ptyrun.py)
#   compare.sh cgi program.prg          output with GTCGI / CGI, no input
#
# XHB_BIN: bin directory of an installed xHarbour (built from
# references/xharbour with make_gnu.sh, see docs/terminal.md).
# RHARBOUR: the rharbour binary (default: target/release in the workspace).
# Results go to the directory of the program: <name>.xh and <name>.rh.
set -e
mode=$1; prg=$2; keys=$3
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
: "${XHB_BIN:?set XHB_BIN to the bin directory of xHarbour}"
: "${RHARBOUR:=$root/source/rharbour/target/release/rharbour}"
export PATH="$XHB_BIN:$PATH"
dir=$(cd "$(dirname "$prg")" && pwd); name=$(basename "${prg%.prg}")
cd "$dir"
if [ "$mode" = trm ]; then
    xhbmk -static -gttrm -o"$name.xhb" "$name.prg" > "$name.build" 2>&1 || { cat "$name.build"; exit 1; }
    python3 "$here/ptyrun.py" --keys "$keys" -- "./$name.xhb" > "$name.xh"
    python3 "$here/ptyrun.py" --utf8 --keys "$keys" -- "$RHARBOUR" run --gt trm "$name.prg" > "$name.rh"
else
    xhbmk -static -gtcgi -o"$name.xhb" "$name.prg" > "$name.build" 2>&1 || { cat "$name.build"; exit 1; }
    timeout 10 "./$name.xhb" < /dev/null > "$name.xh" 2>&1 || true
    timeout 10 "$RHARBOUR" run --gt cgi "$name.prg" < /dev/null > "$name.rh" 2>&1 || true
fi
diff "$name.xh" "$name.rh" && echo "same"
