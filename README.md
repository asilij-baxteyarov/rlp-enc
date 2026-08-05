# rlp-enc

A small RLP encoder for Ethereum-style byte arrays. It accepts hex scalars and bracketed lists, then prints the canonical RLP encoding as lowercase hex.

## What it handles

- Single bytes below `0x80` encode as themselves.
- Byte strings use the short or long string prefix based on payload length.
- Lists use the short or long list prefix based on encoded payload length.
- Nested lists use `[` and `]`.
- A top-level comma expression becomes a list; a single scalar stays a scalar.
- Empty bytes (`0x`) and empty lists (`[]`) are valid.

## Usage

```sh
cargo run -- 0x01,0x02,0x03
# c3010203

cargo run -- '[0x01,0x02],0x03'
# c4c2010203
```

The command prints one line of lowercase hex and exits `0`. Parse errors go to stderr and exit `1`; missing input exits `2`.

## Caveats

- Hex values require the `0x` prefix and an even number of digits.
- This is an encoder only; it does not sign transactions or validate Ethereum payload semantics.
- Whitespace around items is allowed, but whitespace inside a hex value is not.
- Very large payloads are supported by the length-prefix logic, though the CLI is intended for small examples.

## Tests

```sh
cargo test
```
