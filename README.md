bip39
=====

A Rust implementation of [BIP-39](https://github.com/bitcoin/bips/blob/master/bip-0039.mediawiki)
mnemonic codes.


## Word lists (languages)

We support all languages
[specified in the BIP-39 standard](https://github.com/bitcoin/bips/blob/master/bip-0039/bip-0039-wordlists.md)
as of writing.

The English language is always loaded and other languages can be loaded using the corresponding feature.

Use the `all-languages` feature to enable all languages.

- English (always enabled)
- Simplified Chinese (`chinese-simplified`)
- Traditional Chinese (`chinese-traditional`)
- Czech (`czech`)
- French (`french`)
- Italian (`italian`)
- Japanese (`japanese`)
- Korean (`korean`)
- Portuguese (`portuguese`)
- Spanish (`spanish`)


## Binary size

Word lists are stored in a compact form that avoids keeping a pointer and a length for each
word. `Language::word_list` and the deprecated `Language::words_by_prefix` hand out slices of
`&str` and therefore pull an additional table of roughly 16 KiB (32-bit targets) or 32 KiB
(64-bit targets) per enabled language into binaries that call them.

If binary size matters for your application, use `Mnemonic::words` to iterate over a phrase,
`Language::word_at` to get a word by index, and `Language::words_by_prefix_iter` for
autocomplete instead.


## MSRV

This crate supports Rust v1.56.1 and up and works with `no_std`.

The `bitcoin_hashes` range dependency effects the MSRV as follows

- `bitcoin_hashes v0.14`: MSRV v1.56.1
- `bitcoin_hashes v0.15` and `v0.16`: MSRV v1.63.0
- `bitcoin_hashes v0.17` and up, including `v1.x`: MSRV v1.74.0

When using older version of Rust, you might have to pin the versions of several crates, for an up-to-date list refer to [`contrib/test.sh`](contrib/test.sh):

```bash
cargo update --package "libc" --precise "0.2.163"
cargo update --package "ppv-lite86" --precise "0.2.17"
cargo update --package "zeroize" --precise "1.6.0"
cargo update --package "zeroize_derive" --precise "1.4.3"
cargo update --package "proc-macro2" --precise "1.0.101"
cargo update --package "quote" --precise "1.0.40"
cargo update --package "unicode-ident" --precise "1.0.22"
```
