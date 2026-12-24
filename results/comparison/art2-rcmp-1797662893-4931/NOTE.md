# Comparison between runtimes, run art2-rcmp-1797662893-4931: 3 hosts, exploratory

- Commit that was measured: 30f7295e0739b63b27c38fd9cf95423e29babb79
- Hosts launched: 3
- Runs per cell: 30
- Bucket name: compared with every file, not found
- Phase left out: host-0/phase1 (1474 files). host-0/phase2 has each of them: byte for byte, or, for index.csv and status.txt, as its first lines
- Phase left out: host-1/phase1 (1474 files). host-1/phase2 has each of them: byte for byte, or, for index.csv and status.txt, as its first lines
- Phase left out: host-2/phase1 (1474 files). host-2/phase2 has each of them: byte for byte, or, for index.csv and status.txt, as its first lines

`host-<i>/phase<n>/` has the raw files of each host: one JSON file per run, `index.csv`, the order of the runs, and the state
of the host. Only the last phase of each host is here, since it repeats the earlier one. `report/` was made from them by `scripts/round2_all.sh`.
`report-aa/` was made in the same way, with the A/A contrasts of `configs/comparison/aa.trials`.
The report was made before the repeated phases were left out. So `index_sha256` in `report/PERCENTILES.md`, a checksum of all the
`index.csv` files that were read, is not the one of the files here. A repeated row is counted once, so no other value depends on it.
Left out: the tarballs these files came in, and empty `.err` files. Every file is here byte for byte as it was collected;
`shasum -a 256 -c SHA256SUMS`, run in this folder, checks that.
