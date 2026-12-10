# Contributing

Small PRs, one concern each. Before you push:

```bash
cargo fmt --check   # not enforced yet, the code predates it
cargo clippy --release --all-targets -- -D warnings
cargo test --release
gitleaks detect --config .gitleaks.toml --redact
```

If you change a script, add or update its test in `tests/sh/` first and watch it fail.

Never commit credentials, AWS account/instance/AMI/volume/bucket identifiers or IPs. `pre-commit install` sets up the gitleaks hook. Raw data files under `data/` are never edited by hand.

Contributions are dual-licensed MIT OR Apache-2.0, same as the repo.
