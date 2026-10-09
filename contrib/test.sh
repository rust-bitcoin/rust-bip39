#!/bin/sh

set -ex

FEATURES="serde rand all-languages chinese-simplified chinese-traditional czech french italian japanese korean portuguese spanish"

# The optional async API uses AsyncFn, stabilized in Rust 1.85.
if [ "$(rustc --version | cut -d. -f2)" -ge 85 ]; then
    FEATURES="$FEATURES async"
fi

cargo --version
rustc --version

# Pin dependencies as required if we are using MSRV toolchain.
if cargo --version | grep "1\.56"; then
    cp Cargo-minimal.lock Cargo.lock
    cargo check --locked
    rm Cargo.lock

    cargo update --package "bitcoin_hashes" --precise "0.14.0"
    cargo update --package "rand" --precise "0.7.0"
    cargo update --package "libc" --precise "0.2.163"
    cargo update --package "ppv-lite86" --precise "0.2.17"
    cargo update --package "zeroize" --precise "1.6.0"
    cargo update --package "zeroize_derive" --precise "1.4.3"
    cargo update --package "proc-macro2" --precise "1.0.101"
    cargo update --package "quote" --precise "1.0.40"
    cargo update --package "unicode-ident" --precise "1.0.22"
fi

echo "********* Testing std *************"
# Test without any features other than std first
cargo test --verbose --no-default-features --features="std"

echo "********* Testing default *************"
# Then test with the default features
cargo test --verbose

# Build specific features
for feature in ${FEATURES}
do
    cargo build --verbose --features="$feature" --no-default-features
done

cargo build --verbose --features="zeroize" --no-default-features

if [ "$DO_NO_STD" = true ]
then
    echo "********* Testing no-std build *************"
    # Build no_std, to make sure that cfg(test) doesn't hide any issues
    cargo build --verbose --no-default-features

    # Build std + no_std, to make sure they are not incompatible
    cargo build --verbose
    # Test no_std
    cargo test --verbose --no-default-features

    # Build all features
    cargo build --verbose --features="$FEATURES" --no-default-features

    # Build specific features
    for feature in ${FEATURES}
    do
        cargo build --verbose --features="$feature" --no-default-features
    done

    cargo build --verbose --features="zeroize" --no-default-features
fi

# Test each feature
for feature in ${FEATURES}
do
    echo "********* Testing $feature *************"
    cargo test --verbose --features="$feature"
done
