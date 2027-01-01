# openmind, the command line tool

Runs a studio's [Openmind](../../README.md) from a terminal, a script or an assistant such as Claude Code.
It works with every instance, hosted or self-hosted. Why it is as it is: [section 25 of the design](../../docs/design/25-command-line.md).

It is not on npm yet. From this repository, with Node 22.20 or newer (of 24, from 24.5 on):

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

On Windows, write an input with quotes into a file: `--input @tag.json`.

An instance on your own computer has the address that `wrangler dev` prints, such as `localhost:8787`.

| Variable | What it does |
|---|---|
| `OPENMIND_PROFILE` | The sign-in to act with, like `--profile` |
| `OPENMIND_ADDRESS`, `OPENMIND_KEY` | Act with an API key and no sign-in, for a build or a server. They count before the current sign-in; `--profile` counts before them |
| `HTTPS_PROXY`, `NO_PROXY` | As usual, from Node 22.21 on |
| `NODE_EXTRA_CA_CERTS` | The certificate of an instance that has a private one |
| `OPENMIND_CONFIG_DIR` | Where sign-ins are kept. Otherwise `~/.config/openmind`, and on Windows `%LOCALAPPDATA%\openmind` |
