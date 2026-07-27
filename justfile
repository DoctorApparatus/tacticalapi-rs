set shell := ["bash", "-euo", "pipefail", "-c"]

default: check

check:
    cargo check --all-features

build:
    cargo build --all-features

test:
    cargo test --all-features

fmt:
    cargo fmt --all

lint:
    cargo clippy --all-features --all-targets -- -D warnings

example-print-situation *args:
    cargo run --example print_situation --features grpc -- {{args}}
