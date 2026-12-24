# Throughput, run art2-rtput-1798061132-29923: 2 hosts

- Commit that was measured: b583593d57712c12f16ae8d203cad9c4d16da7aa
- Hosts launched: 2

`host-<i>/` has the commit (`env.txt`), the order of the runs, and how the host ended (`status.txt`).
`report/nagle-echo64r.md` was made with `scripts/tput_verdict.py --nagle` from the host files.
Not here: the host files (below), the tarballs they came in, and the file of each single run, whose line is in the host file.
`shasum -a 256 -c SHA256SUMS`, run in this folder, checks the files that are here.

## The host files
`host-<i>.jsonl` has one line for each run, with its search, its points and their histograms, as it was collected. These files are too large for git, so they are
in the GitHub release `data-art2-rtput-1798061132-29923`:

- Archive: `art2-rtput-1798061132-29923-host-files.tar.xz`
- Size: 32,896,036 bytes, unpacked 68,710,459
- SHA-256: `48d69620e2f82387d93edde8d2a74570a370be308df0361aad4902ede8eefc0a`

To download, check and score them again, from the top folder of the repository:

```
mkdir -p host-files
curl -fL -o host-files/art2-rtput-1798061132-29923-host-files.tar.xz https://github.com/2Ahmedsquared2/async-runtime-latency-study/releases/download/data-art2-rtput-1798061132-29923/art2-rtput-1798061132-29923-host-files.tar.xz
curl -fL -o host-files/art2-rtput-1798061132-29923-SHA256SUMS https://github.com/2Ahmedsquared2/async-runtime-latency-study/releases/download/data-art2-rtput-1798061132-29923/art2-rtput-1798061132-29923-SHA256SUMS
echo "48d69620e2f82387d93edde8d2a74570a370be308df0361aad4902ede8eefc0a  host-files/art2-rtput-1798061132-29923-host-files.tar.xz" | shasum -a 256 -c -
tar -xf host-files/art2-rtput-1798061132-29923-host-files.tar.xz -C host-files
(cd host-files && shasum -a 256 -c art2-rtput-1798061132-29923-SHA256SUMS)
python3 scripts/tput_verdict.py --nagle host-files/art2-rtput-1798061132-29923/host-0/host-0.jsonl host-files/art2-rtput-1798061132-29923/host-1/host-1.jsonl | diff results/throughput/art2-rtput-1798061132-29923/report/nagle-echo64r.md -
```

The last command prints nothing when the report is the same.
