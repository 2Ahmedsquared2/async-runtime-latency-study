# Throughput, run art2-rtput-1798021656-24936: 2 hosts

- Commit that was measured: 5442b7277dbb94342fa566cc281a0459e8a40241
- Hosts launched: 2

`host-<i>/` has the commit (`env.txt`), the order of the runs, and how the host ended (`status.txt`).
`report/t1-echo64r.md` was made with `scripts/tput_verdict.py --runs 20` from the host files, and `figures/` from that report with `scripts/tput_figures.py`.
Not here: the host files (below), the tarballs they came in, and the file of each single run, whose line is in the host file.
`shasum -a 256 -c SHA256SUMS`, run in this folder, checks the files that are here.

## The host files
`host-<i>.jsonl` has one line for each run, with its search, its points and their histograms, as it was collected. These files are too large for git, so they are
in the GitHub release `data-art2-rtput-1798021656-24936`:

- Archive: `art2-rtput-1798021656-24936-host-files.tar.xz`
- Size: 42,454,320 bytes, unpacked 91,281,399
- SHA-256: `43bb05e71b84e42ca380a4ffbe1e9523582e55513495b25a346c33aa300b4740`

To download, check and score them again, from the top folder of the repository:

```
mkdir -p host-files
curl -fL -o host-files/art2-rtput-1798021656-24936-host-files.tar.xz https://github.com/2Ahmedsquared2/async-runtime-latency-study/releases/download/data-art2-rtput-1798021656-24936/art2-rtput-1798021656-24936-host-files.tar.xz
curl -fL -o host-files/art2-rtput-1798021656-24936-SHA256SUMS https://github.com/2Ahmedsquared2/async-runtime-latency-study/releases/download/data-art2-rtput-1798021656-24936/art2-rtput-1798021656-24936-SHA256SUMS
echo "43bb05e71b84e42ca380a4ffbe1e9523582e55513495b25a346c33aa300b4740  host-files/art2-rtput-1798021656-24936-host-files.tar.xz" | shasum -a 256 -c -
tar -xf host-files/art2-rtput-1798021656-24936-host-files.tar.xz -C host-files
(cd host-files && shasum -a 256 -c art2-rtput-1798021656-24936-SHA256SUMS)
python3 scripts/tput_verdict.py --runs 20 host-files/art2-rtput-1798021656-24936/host-0/host-0.jsonl host-files/art2-rtput-1798021656-24936/host-1/host-1.jsonl | diff results/throughput/art2-rtput-1798021656-24936/report/t1-echo64r.md -
```

The last command prints nothing when the report is the same.
