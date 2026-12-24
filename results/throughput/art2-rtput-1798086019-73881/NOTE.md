# Throughput, run art2-rtput-1798086019-73881: 2 hosts

- Commit that was measured: 889997e149c0ac4a830c4c5ebf3533ac2038394d
- Hosts launched: 2

`host-<i>/` has the commit (`env.txt`), the order of the runs, and how the host ended (`status.txt`).
`report/rounds-echo64r.md` was made with `scripts/tput_verdict.py --rounds` from the host files.
Not here: the host files (below), the tarballs they came in, and the file of each single run, whose line is in the host file.
`shasum -a 256 -c SHA256SUMS`, run in this folder, checks the files that are here.

## The host files
`host-<i>.jsonl` has one line for each run, with its search, its points and their histograms, as it was collected. These files are too large for git, so they are
in the GitHub release `data-art2-rtput-1798086019-73881`:

- Archive: `art2-rtput-1798086019-73881-host-files.tar.xz`
- Size: 335,504 bytes, unpacked 2,842,875
- SHA-256: `1b58daf5cc2d5604cac60410587f27e72815c71d488b792c726dc2fd8c11861d`

To download, check and score them again, from the top folder of the repository:

```
mkdir -p host-files
curl -fL -o host-files/art2-rtput-1798086019-73881-host-files.tar.xz https://github.com/2Ahmedsquared2/async-runtime-latency-study/releases/download/data-art2-rtput-1798086019-73881/art2-rtput-1798086019-73881-host-files.tar.xz
curl -fL -o host-files/art2-rtput-1798086019-73881-SHA256SUMS https://github.com/2Ahmedsquared2/async-runtime-latency-study/releases/download/data-art2-rtput-1798086019-73881/art2-rtput-1798086019-73881-SHA256SUMS
echo "1b58daf5cc2d5604cac60410587f27e72815c71d488b792c726dc2fd8c11861d  host-files/art2-rtput-1798086019-73881-host-files.tar.xz" | shasum -a 256 -c -
tar -xf host-files/art2-rtput-1798086019-73881-host-files.tar.xz -C host-files
(cd host-files && shasum -a 256 -c art2-rtput-1798086019-73881-SHA256SUMS)
python3 scripts/tput_verdict.py --rounds host-files/art2-rtput-1798086019-73881/host-0/host-0.jsonl host-files/art2-rtput-1798086019-73881/host-1/host-1.jsonl | diff results/throughput/art2-rtput-1798086019-73881/report/rounds-echo64r.md -
```

The last command prints nothing when the report is the same.
