# screening-next, run art2-rnext-1798015336-53530: 2 hosts, exploratory

- Commit that was measured: 2dbb9f0ca07cb397beffe1dc0d2acd4d1b2dd646
- Hosts launched: 2
- Runs per cell: 10
- Bucket name: compared with every file, not found

`host-<i>/phase<n>/` has the raw files of each host: one JSON file per run, `index.csv`, the order of the runs, and the state
of the host. The last phase repeats the rows of the one before it. `report/` was made from them by `scripts/screening_next_score.py`.
Left out: the tarballs these files came in, and empty `.err` files. Every file is here byte for byte as it was collected;
`shasum -a 256 -c SHA256SUMS`, run in this folder, checks that.
