# Exceptions to the lint rules

Each exception in the code has one row here, or the commit is refused. In Rust an exception is
`#[expect(rule, reason = "...")]` on one item; in TypeScript it is `eslint-disable-next-line rule -- reason`.

| File | Rule | Why |
| ---- | ---- | --- |
