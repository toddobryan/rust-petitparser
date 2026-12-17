# The checks to pass before pushing, cheapest first, so a red one stops early.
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

# Format in place.
fmt-fix:
    cargo fmt --all
