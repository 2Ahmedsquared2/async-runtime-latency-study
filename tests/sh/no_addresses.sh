#!/usr/bin/env bash
# scripts/check_no_addresses.py: no host address in a tracked file name, or inside a file under results/ or data/.
# The samples are in a scratch repository; their addresses are from the ranges kept for documentation.
set -euo pipefail
cd "$(dirname "$0")/../.."
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE
CHECK=$PWD/scripts/check_no_addresses.py
Q=$(mktemp -d "${TMPDIR:-/tmp}/no-addresses.XXXXXX"); trap 'rm -rf "$Q"' EXIT
bad=0
t() { local name=$1; shift; if "$@"; then echo "ok   $name"; else echo "FAIL $name: rc=$rc $(head -3 "$Q/out")"; bad=1; fi; }
# try PATH [TEXT]: a repository with that one file added; output in $Q/out, exit status in $rc
try() { rm -rf "$Q/r"; mkdir -p "$Q/r/$(dirname "$1")"; git -C "$Q/r" init -q; printf '%s\n' "${2:-x}" > "$Q/r/$1"
  git -C "$Q/r" add -f .; check; }
check() { rc=0; python3 "$CHECK" "$Q/r" > "$Q/out" 2>&1 || rc=$?; }
passes() { [ "$rc" = 0 ]; }
# caught WHERE: fails, names that place, and prints no part of the address
caught() { [ "$rc" = 1 ] && grep -qF -- "$1" "$Q/out" && ! grep -Eq '203[.-]0|113[.-]7|198[.-]51' "$Q/out"; }

# file names
try docs/run-203.0.113.7.md;               t "name: dotted" caught 'docs/run-<address>.md'
try results/203.0.113.7/x.json;            t "name: dotted, as a folder" caught 'results/<address>/x.json'
try results/ip-203-0-113-7/x.json;         t "name: ip-a-b-c-d" caught 'results/<address>/x.json'
try results/IP-203-0-113-7.log;            t "name: ip- in capitals" caught 'results/<address>.log'
try results/a_ip-203-0-113-7_b;            t "name: ip- after an underscore" caught 'results/a_<address>_b'
try results/ec2-203-0-113-7.compute.txt;   t "name: the public ec2- form" caught 'results/<address>.compute.txt'
try src/203.0.113.7-198.51.100.2.rs;       t "name: two of them" caught 'src/<address>-<address>.rs'
try $'results/a\n203.0.113.7.txt';         t "name: with a line break in it" caught 'a\n<address>.txt'
try results/host-0/x.json;                 t "name: host-0 is fine" passes
try results/zip-203-0-113-7.txt;           t "name: zip-... is not ip-..." passes
try results/ip-2026-12-13-1.txt;           t "name: a date after ip- is not an address" passes

# contents
try results/a.json $'{\n"host": "203.0.113.7"}'; t "results/: file and line are named" caught 'results/a.json:2:'
try data/a.csv 'x,ip-203-0-113-7.ec2.internal,1'; t "data/: ip-a-b-c-d" caught 'data/a.csv:1:'
try results/a.txt '203.0.113.7:8080';      t "results/: with a port" caught 'results/a.txt:1:'
try results/a.txt 'bye 203.0.113.7.';      t "results/: at the end of a sentence" caught 'results/a.txt:1:'
try results/a.bin $'\x01\xff203.0.113.7';  t "results/: bytes that are not text" caught 'results/a.bin:1:'
try results/ip-203-0-113-7.txt 'at 198.51.100.2'; t "both: the name is hidden in the line for the content too" caught 'results/<address>.txt:1:'
try docs/a.md 'for example 203.0.113.7';   t "contents outside results/ and data/ are not read" passes

# loopback and the unspecified address name no host: allowed. The rest of 0.x and the private ranges are not.
for a in 127.0.0.1 127.0.0.53 0.0.0.0 ip-127-0-0-1; do try results/a.txt "bind $a:80"; t "allowed: $a" passes; done
try results/run-127.0.0.1.txt;             t "allowed in a name: 127.0.0.1" passes
for a in 10.0.0.5 172.16.0.5 192.168.0.5 0.0.0.1 128.0.0.1; do try results/a.txt "bind $a:80"; t "refused: $a" eval '[ $rc = 1 ] && ! grep -qF "$a" "$Q/out"'; done
try results/a.txt '127.0.0.1 203.0.113.7'; t "a loopback address does not hide another on its line" caught 'results/a.txt:1:'

# versions: three or five parts, or a part above 255, are not addresses. Four small parts cannot be told apart: refused.
for a in 1.88.0 6.1.112-122.189.amzn2023 203.0.113.7.1 11.5.0.20240719 120.0.6099.109 0.1234.5.6; do try results/a.txt "version $a"; t "version: $a" passes; done
for a in v2.3.4.5 2.3.4.5-rc1; do try results/a.txt "version $a"; t "version of four small parts: $a" eval '[ $rc = 1 ]'; done

# what is staged counts, not what is in the folder
try results/a.txt 'at 203.0.113.7'; echo clean > "$Q/r/results/a.txt"; check
t "a staged address is found after the file was cleaned but not added" caught 'results/a.txt:1:'
try results/a.txt clean; echo 'at 203.0.113.7' > "$Q/r/results/new.txt"; check
t "a file git does not track is left alone" passes
rm -rf "$Q/r"; mkdir "$Q/r"; GIT_CEILING_DIRECTORIES=$Q check
t "outside a repository it fails instead of finding nothing" eval '[ $rc = 1 ] && grep -q "git ls-files failed" "$Q/out"'

rc=0; python3 "$CHECK" > "$Q/out" 2>&1 || rc=$?
t "this repository" passes
grep -q 'check_no_addresses.py' scripts/local-checks.sh || { echo "FAIL local-checks.sh does not run the check"; bad=1; }
[ $bad = 0 ] && echo OK-NO-ADDRESSES
exit $bad
