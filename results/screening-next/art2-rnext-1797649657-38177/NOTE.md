# screening-next, run art2-rnext-1797649657-38177: 2 hosts, exploratory

- Commit that was measured: df5a5ee4c5e48861ceb5a15fd4a513cfea60d008
- Hosts launched: 2
- Runs per cell: 10
- Bucket name: NOT compared with the files. Reason given: the launch record is gone. Every bucket name that is still on record was looked for, without a hit

`host-<i>/phase<n>/` has the raw files of each host: one JSON file per run, `index.csv`, the order of the runs, and the state
of the host. The last phase repeats the rows of the one before it. `report/` was made from them by `scripts/screening_next_score.py`.
Left out: the tarballs these files came in, and empty `.err` files. Every file is here byte for byte as it was collected;
`shasum -a 256 -c SHA256SUMS`, run in this folder, checks that.
