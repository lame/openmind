# Openmind

Read `README.md` for the layout and commands, and `docs/reuse-map.md` before bringing anything over
from `lame/mat_and_maternity`.

- That repository runs a real studio. Never copy its data, client details, account ids, addresses,
  photos or copy here. Bring over rules and tests, with made-up test data.
- Rules go in `crates/core`, which reads no clock, network or storage. `crates/api` connects them to
  Cloudflare.
- Money is `Cents`, never a float. A studio's time zone is always passed in, never assumed.
- Studio names, prices, time zones and languages are data, never constants in code.
