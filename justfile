# Everything CI runs, so a red build is reproducible locally.
ci: fmt clippy test docs

fmt:
    cargo fmt --all --check

clippy:
    cargo clippy --workspace --all-targets -- -D warnings

# nextest (`cargo install cargo-nextest --locked`) skips doctests, so they
# run separately.
#
# `just test some_filter` filters the nextest run as usual.
test *args:
    cargo nextest run --workspace {{args}}
    cargo test --doc --workspace

docs:
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --document-private-items

# Once per clone: the pre-commit hook checks formatting.
hooks:
    git config core.hooksPath .githooks
    @echo "core.hooksPath -> .githooks (pre-commit: cargo fmt --all --check)"

# Format in place, which is what the pre-commit hook tells you to run.
fmt-fix:
    cargo fmt --all
