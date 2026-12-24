# Throughput, run art2-rtput-1798086029-74038: 2 hosts

- Commit that was measured: 889997e149c0ac4a830c4c5ebf3533ac2038394d
- Hosts launched: 2

`host-<i>/` has the commit (`env.txt`), the order of the runs, and how the host ended (`status.txt`).
`report/rounds-echo4kr.md` was made with `scripts/tput_verdict.py --rounds` from the host files.
Not here: the host files (below), the tarballs they came in, and the file of each single run, whose line is in the host file.
`shasum -a 256 -c SHA256SUMS`, run in this folder, checks the files that are here.

## The host files
`host-<i>.jsonl` has one line for each run, with its search, its points and their histograms, as it was collected. These files are too large for git, so they are
in the GitHub release `data-art2-rtput-1798086029-74038`:

- Archive: `art2-rtput-1798086029-74038-host-files.tar.xz`
- Size: 334,500 bytes, unpacked 2,811,291
- SHA-256: `bcc816627993b53118db7cdc2b4e6b53b15dff77c7add04c0e594391ffc8366d`

To download, check and score them again, from the top folder of the repository:

```
mkdir -p host-files
curl -fL -o host-files/art2-rtput-1798086029-74038-host-files.tar.xz https://github.com/2Ahmedsquared2/async-runtime-latency-study/releases/download/data-art2-rtput-1798086029-74038/art2-rtput-1798086029-74038-host-files.tar.xz
curl -fL -o host-files/art2-rtput-1798086029-74038-SHA256SUMS https://github.com/2Ahmedsquared2/async-runtime-latency-study/releases/download/data-art2-rtput-1798086029-74038/art2-rtput-1798086029-74038-SHA256SUMS
echo "bcc816627993b53118db7cdc2b4e6b53b15dff77c7add04c0e594391ffc8366d  host-files/art2-rtput-1798086029-74038-host-files.tar.xz" | shasum -a 256 -c -
tar -xf host-files/art2-rtput-1798086029-74038-host-files.tar.xz -C host-files
(cd host-files && shasum -a 256 -c art2-rtput-1798086029-74038-SHA256SUMS)
python3 scripts/tput_verdict.py --rounds host-files/art2-rtput-1798086029-74038/host-0/host-0.jsonl host-files/art2-rtput-1798086029-74038/host-1/host-1.jsonl | diff results/throughput/art2-rtput-1798086029-74038/report/rounds-echo4kr.md -
```

The last command prints nothing when the report is the same.
