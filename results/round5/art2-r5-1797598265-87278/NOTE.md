# Round 5, run art2-r5-1797598265-87278: 2 hosts, exploratory

- Commit that was measured: 1f2e14acb218e01eb8825bf2cdbfb1c544696a59
- Hosts launched: 2
- Runs per cell: 10
- Bucket name: compared with every file, not found

`host-<i>/phase<n>/` has the raw files of each host: one JSON file per run, `index.csv`, the order of the runs, and the state
of the host. The last phase repeats the rows of the one before it. `report/` was made from them by `scripts/round2_all.sh`.
Left out: the tarballs these files came in, and empty `.err` files. Every file is here byte for byte as it was collected;
`shasum -a 256 -c SHA256SUMS`, run in this folder, checks that.
