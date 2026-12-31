import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { isFields, parseJson, type Fields } from './json.ts';
import { createFakeWorld } from './testing.ts';
import {
  claimHash,
  newClaim,
  openRoot,
  readTicket,
  rootKeyName,
  takeOf,
  type Ticket,
} from './ticket.ts';

interface Vector {
  readonly secret: string;
  readonly origin: string;
  readonly root: string;
  readonly nonce: string;
  readonly take: string;
  readonly sealed: string;
}

function stringOf(fields: Fields, name: string): string {
  const value = fields[name];
  if (typeof value !== 'string') {
    throw new Error(`The move vector is missing ${name}.`);
  }
  return value;
}

function vector(): Vector {
  const raw = parseJson(
    readFileSync(join(import.meta.dirname, '../../crates/core/src/moving/vector.json'), 'utf8'),
  );
  if (!isFields(raw)) {
    throw new Error('The move vector is not an object.');
  }
  return {
    secret: stringOf(raw, 'secret'),
    origin: stringOf(raw, 'origin'),
    root: stringOf(raw, 'root'),
    nonce: stringOf(raw, 'nonce'),
    take: stringOf(raw, 'take'),
    sealed: stringOf(raw, 'sealed'),
  };
}

function textOf(secret: string, origin: string): string {
  return `openmind-move-1.${secret}.${origin}`;
}

function mustRead(text: string): Ticket {
  const ticket = readTicket(text);
  if (ticket === null) {
    throw new Error(`This should be a ticket: ${text}`);
  }
  return ticket;
}

function changeLast(text: string): string {
  const last = text.slice(-1);
  const other = last === 'A' ? 'B' : 'A';
  return `${text.slice(0, -1)}${other}`;
}

describe('move ticket', () => {
  it('reads the vector, derives its take proof, and opens its sealed root', () => {
    const v = vector();
    const ticket = mustRead(`  ${textOf(v.secret, v.origin)}  `);
    expect(ticket.from).toBe(v.origin);
    expect(takeOf(ticket)).toBe(v.take);
    expect(openRoot(ticket, v.sealed)).toBe(v.root);
  });

  it('refuses a changed take, changed sealed root, another secret and another origin', () => {
    const v = vector();
    const ticket = mustRead(textOf(v.secret, v.origin));
    const otherSecret = changeLast(v.secret);
    const otherTicket = mustRead(textOf(otherSecret, v.origin));
    expect(takeOf(otherTicket)).not.toBe(v.take);
    expect(openRoot(otherTicket, v.sealed)).toBeNull();
    const otherOrigin = mustRead(textOf(v.secret, 'https://other.example.com'));
    expect(openRoot(otherOrigin, v.sealed)).toBeNull();
    expect(openRoot(ticket, changeLast(v.sealed))).toBeNull();
    expect(openRoot(ticket, 'not base64!')).toBeNull();
    expect(openRoot(ticket, v.sealed.slice(0, -1))).toBeNull();
  });

  it('refuses every bad form of ticket', () => {
    const good = textOf('A'.repeat(43), 'https://old.example.com');
    const secret = 'A'.repeat(43);
    const noncanonical = `${'A'.repeat(42)}B`;
    const cases = [
      '',
      'openmind-move-2.abc',
      `${good}.`,
      textOf('A'.repeat(42), 'https://old.example.com'),
      textOf(noncanonical, 'https://old.example.com'),
      textOf(secret, ''),
      textOf(secret, 'https://old.example.com/path'),
      textOf(secret, 'https://user@old.example.com'),
      textOf(secret, 'https://old.example.com?x=1'),
      textOf(secret, 'https://old.example.com#x'),
      textOf(secret, 'http://old.example.com'),
      textOf(secret, 'http://localhost'),
      textOf(secret, 'http://localhost:0'),
      textOf(secret, 'http://localhost:70000'),
      textOf(secret, 'https://'),
      textOf(secret, 'https://-bad.example.com'),
      textOf(secret, 'https://old..example.com'),
      textOf(secret, 'https://old.example.com.'),
      `${good}x${'y'.repeat(300)}`,
    ];
    for (const one of cases) {
      expect(readTicket(one), one).toBeNull();
    }
    expect(readTicket(textOf(secret, 'http://localhost:3000'))).not.toBeNull();
    expect(readTicket(textOf(secret, 'http://127.0.0.1:8080'))).not.toBeNull();
    expect(readTicket(textOf(secret, 'https://old.example.com:8443'))).not.toBeNull();
    expect(readTicket(textOf(secret, 'https://localhost'))).not.toBeNull();
  });

  it('keeps the secret out of the ticket value', () => {
    const v = vector();
    const ticket = mustRead(textOf(v.secret, v.origin));
    expect(JSON.stringify(ticket)).not.toContain(v.secret);
    const shown = Object.values(ticket).join(' ');
    expect(shown).not.toContain(v.secret);
  });

  it('derives the same root key name as the made-up Cloudflare does', () => {
    const v = vector();
    const fake = createFakeWorld();
    expect(rootKeyName(v.root)).toBe(fake.rootKeyName(v.root));
    expect(rootKeyName(v.root)).toHaveLength(22);
  });

  it('makes a fresh claim and hashes its text', () => {
    const fake = createFakeWorld();
    const first = newClaim(fake);
    const second = newClaim(fake);
    expect(first).toHaveLength(43);
    expect(second).toHaveLength(43);
    expect(first).not.toBe(second);
    const expected = createHash('sha256').update(first, 'utf8').digest('base64url');
    expect(claimHash(first)).toBe(expected);
  });
});
