# Exceptions to the lint rules

Each exception in the code has one row here, or the commit is refused. In Rust an exception is
`#[expect(rule, reason = "...")]` on one item; in TypeScript it is `eslint-disable-next-line rule -- reason`.

| File | Rule | Why |
| ---- | ---- | --- |
| `crates/adapters/src/client.rs` | `clippy::disallowed_methods` | The one place that may call `Http::send` |
| `crates/adapters/src/stream.rs` | `clippy::as_conversions` | Lengths come as fractions of seconds. The number is cut to the range first |
| `crates/adapters/src/stream.rs` | `clippy::cast_possible_truncation` | The same |
| `crates/adapters/src/stream.rs` | `clippy::cast_sign_loss` | The same |
| `crates/cloud/src/cloudflare.rs` | `clippy::disallowed_methods` | The Cloudflare API client for the managed service sends its own calls |
| `crates/contract/src/checkout.rs` | `clippy::struct_excessive_bools` | What the card form shows: a page reads each of them by its name |
| `crates/contract/src/joining.rs` | `clippy::struct_excessive_bools` | What each of two records holds: a page shows each of them by its name |
| `crates/contract/src/me.rs` | `clippy::struct_excessive_bools` | What is so about one person: a page reads each of them by its name |
| `crates/contract/src/next.rs` | `clippy::too_many_lines` | A list with one line for each code, and nothing to follow |
| `crates/contract/src/payment_box.rs` | `clippy::struct_excessive_bools` | The same, for the payment box |
| `crates/contract/src/problem.rs` | `clippy::too_many_lines` | A list with one line for each code, and nothing to follow |
| `crates/core/src/experiment/judge.rs` | `clippy::float_arithmetic` | What we believe about one rate: chances are no whole numbers |
| `crates/core/src/experiment/judge.rs` | `clippy::float_arithmetic` | The chances of all versions, from the same |
| `crates/core/src/measure/judge.rs` | `clippy::float_arithmetic` | What the numbers of all visitors say about a test on a flag: averages and chances |
| `crates/core/src/measure/numbers.rs` | `clippy::float_arithmetic` | The functions of statistics for it |
| `crates/platform/src/ambient.rs` | `clippy::expect_used` | Without random bytes, keys could be guessed, so nothing may go on |
| `crates/ports/src/repos/directory.rs` | `clippy::struct_excessive_bools` | What is known of an address: each is a column of its own |
| `crates/ports/src/repos/joining.rs` | `clippy::struct_excessive_bools` | What a record holds: each is a question of its own |
| `deploy/src/real.ts` | `no-restricted-globals` | The one place where a request leaves this computer |
| `deploy/src/real.ts` | `no-restricted-syntax` | The one place where the clock is read |
| `packages/cli/src/real.ts` | `no-restricted-globals` | The one place where the command line tool reaches the network |
| `packages/cli/src/real.ts` | `no-restricted-syntax` | The one place where the time comes into the command line tool |
| `packages/sdk/src/calls.ts` | `@typescript-eslint/consistent-type-assertions` | The same in the kit for websites |
| `packages/sdk/src/webhook.ts` | `@typescript-eslint/consistent-type-assertions` | A signed message is known to be ours, and its form comes from the same list of types |
| `tests/worker/src/outbound.rs` | `clippy::disallowed_methods` | Tests `Http::send` itself |
| `tools/board/main.ts` | `no-restricted-syntax` | The one place where the clock is read |
| `web/src/api/client.ts` | `@typescript-eslint/consistent-type-assertions` | The one place where an answer of the server gets its type |
| `web/src/box/main.tsx` | `no-restricted-syntax` | The payment box is a small page of its own, without `browser.ts`. The time comes in here |
| `web/src/elements/flags-server-v1.ts` | `no-restricted-syntax` | A website's own server has no page whose clock could be used. The time comes in here |
| `web/src/i18n/messages.ts` | `@typescript-eslint/only-throw-error` | This is how React is told to wait for texts that are not there yet |
| `web/src/i18n/messages.ts` | `@typescript-eslint/consistent-type-assertions` | Each text is looked up when it is read, and the parts have all of them |
| `web/src/platform/browser.ts` | `no-restricted-syntax` | The one place where the time of the device comes in |
| `web/src/platform/browser.ts` | `no-restricted-syntax` | The one place where chance comes in |
