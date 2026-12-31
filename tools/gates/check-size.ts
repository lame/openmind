import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { gzipSync } from 'node:zlib';
import { report } from './files.ts';

// Our own limit, so that a jump in size is a decision. Cloudflare has had none after compression since
// 2026-09-04, and takes 64 MiB before it on every plan. At this size it still starts as fast as a smaller
// one: docs/design/13-open-points.md, (h).
const LIMIT_KB = 4_200;
const BUILT = 'crates/api/build';

const bytes = readdirSync(BUILT)
  .filter((name) => /\.(?:js|wasm)$/.test(name))
  .map((name) => gzipSync(readFileSync(join(BUILT, name)), { level: 9 }).length)
  .reduce((sum, size) => sum + size, 0);
const size = Math.ceil(bytes / 1_000);

console.log(`The Worker is ${size} kB compressed; the limit is ${LIMIT_KB} kB.`);
report('check-size', size > LIMIT_KB ? [`${size} kB is over the limit`] : []);
