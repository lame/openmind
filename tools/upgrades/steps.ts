import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

/** One step of a database, in the order in which the code runs them. */
export interface Step {
  /** Its file, from the top folder. */
  readonly path: string;
  readonly name: string;
  readonly sql: string;
}

/** Where the code lists the steps of each database, and where the ones that went out are written down. */
export const DATABASES = [
  {
    what: 'the company',
    list: 'crates/store/src/migrations.rs',
    released: 'crates/store/migrations/released.txt',
  },
  {
    what: 'the control plane',
    list: 'crates/cloud/src/book.rs',
    released: 'crates/cloud/migrations/released.txt',
  },
] as const;

const ONE = /name: "(\w+)",\s*sql: include_str!\("([^"]+)"\)/g;

/** The steps that a file of Rust lists. */
export function stepsIn(list: string): Step[] {
  return [...readFileSync(list, 'utf8').matchAll(ONE)].map(([, name = '', file = '']) => {
    const path = join(dirname(list), file);
    return { path, name, sql: readFileSync(path, 'utf8') };
  });
}
