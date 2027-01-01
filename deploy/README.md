# Openmind

Openmind is studio management software that you run in your own Cloudflare account. This program
installs it, updates it, makes backups, and repairs it when something is wrong.

## Before you start

- Node.js 22.20 or newer, or 24.5 or newer
- A Cloudflare account on the Workers Paid plan, with R2 turned on

## Install

    npx openmind-host create --near enam

`--near` is the region where the database is made for good.

Read the guide for the other choices and the steps that follow:
https://github.com/lame/openmind/blob/main/docs/guide/host-it-yourself.md

## License

Elastic License 2.0
