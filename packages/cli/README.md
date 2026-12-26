# openmind, the command line tool

Runs a studio's [Openmind](../../README.md) from a terminal, a script or an assistant such as Claude Code.
It works with every instance, hosted or self-hosted. Why it is as it is: [section 25 of the design](../../docs/design/25-command-line.md).

It is not on npm yet. From this repository, with Node 22.18 or newer:

```bash
npm install
npm run build:cli
npm install --global ./packages/cli
```

Then:

```bash
openmind auth login studio.example       # opens the browser. On a server: add --no-browser
openmind search tag                      # what can it do?
openmind create-tag --help               # what does that take?
openmind create-tag --name Regulars --color '#336699' --dry-run
openmind list-tags
```

For an assistant, one line in its instructions is enough: *Use `openmind`; read `openmind guide` first.*

An instance on your own computer has the address that `wrangler dev` prints, such as `localhost:8787`.

| Variable | What it does |
|---|---|
| `OPENMIND_PROFILE` | The sign-in to act with, like `--profile` |
| `OPENMIND_ADDRESS`, `OPENMIND_KEY` | Act with an API key and no sign-in, for a build or a server |
| `OPENMIND_CONFIG_DIR` | Where sign-ins are kept. Otherwise `~/.config/openmind`, and on Windows `%LOCALAPPDATA%\openmind` |
