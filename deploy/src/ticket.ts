import { createDecipheriv, createHash, hkdfSync } from 'node:crypto';
import type { World } from './world.ts';

const START = 'openmind-move-1.';
const AAD_START = 'openmind-move-1\n';
const SALT = 'openmind move';
const TAKE_INFO = 'take';
const WRAP_INFO = 'root key';
const SECRET_BYTES = 32;
const SECRET_TEXT = 43;
const NONCE_BYTES = 12;
const TAG_BYTES = 16;
const LONGEST = 300;
const LONGEST_HOST = 253;

/** The address of the old instance, and with it the right to ask for its root key. */
export interface Ticket {
  readonly from: string;
}

/** The secret stays out of the ticket, so that no print or log shows it. */
const secrets = new WeakMap<Ticket, Buffer>();

function secretOf(ticket: Ticket): Buffer {
  const secret = secrets.get(ticket);
  if (secret === undefined) {
    throw new Error('This ticket was not read by readTicket.');
  }
  return secret;
}

function decodeBase64url(text: string): Buffer | null {
  if (!/^[A-Za-z0-9_-]*$/u.test(text)) {
    return null;
  }
  const bytes = Buffer.from(text, 'base64url');
  return bytes.toString('base64url') === text ? bytes : null;
}

function derivedKey(secret: Buffer, salt: string, info: string, bytes = 32): Buffer {
  return Buffer.from(hkdfSync('sha256', secret, salt, info, bytes));
}

function isLabel(label: string): boolean {
  if (label === '' || label.startsWith('-') || label.endsWith('-')) {
    return false;
  }
  return /^[A-Za-z0-9-]+$/u.test(label);
}

function isHost(host: string): boolean {
  if (host === '' || host.length > LONGEST_HOST) {
    return false;
  }
  if (host.startsWith('.') || host.endsWith('.')) {
    return false;
  }
  return host.split('.').every(isLabel);
}

function isPort(port: string): boolean {
  if (!/^[1-9][0-9]*$/u.test(port)) {
    return false;
  }
  const value = Number(port);
  return value <= 65_535;
}

function splitOrigin(
  origin: string,
): { host: string; port: string | null; isLocal: boolean } | null {
  if (origin === '' || origin.length > LONGEST) {
    return null;
  }
  const isLocal = !origin.startsWith('https://');
  const prefix = isLocal ? 'http://' : 'https://';
  if (!origin.startsWith(prefix)) {
    return null;
  }
  const rest = origin.slice(prefix.length);
  if (/[/?#@\u0000-\u0020\u007f]/u.test(rest)) {
    return null;
  }
  const colon = rest.indexOf(':');
  const host = colon === -1 ? rest : rest.slice(0, colon);
  const port = colon === -1 ? null : rest.slice(colon + 1);
  return { host, port, isLocal };
}

/** Whether this is an address of an instance: https anywhere, or http only on this computer. */
export function isGoodOrigin(origin: string): boolean {
  const parts = splitOrigin(origin);
  if (parts === null || !isHost(parts.host)) {
    return false;
  }
  if (parts.isLocal) {
    const isOwn = parts.host === 'localhost' || parts.host === '127.0.0.1';
    return isOwn && parts.port !== null && isPort(parts.port);
  }
  return parts.port === null || isPort(parts.port);
}

/** Strict: only the one form that the old instance writes is read. */
export function readTicket(text: string): Ticket | null {
  const trimmed = text.trim();
  if (trimmed.length > LONGEST || !trimmed.startsWith(START)) {
    return null;
  }
  const body = trimmed.slice(START.length);
  const dot = body.indexOf('.');
  if (dot === -1) {
    return null;
  }
  const secretText = body.slice(0, dot);
  const from = body.slice(dot + 1);
  if (secretText.length !== SECRET_TEXT || !isGoodOrigin(from)) {
    return null;
  }
  const secret = decodeBase64url(secretText);
  if (secret?.length !== SECRET_BYTES) {
    return null;
  }
  const ticket: Ticket = { from };
  secrets.set(ticket, secret);
  return ticket;
}

/** What proves that whoever has the ticket has it, without giving the ticket away. */
export function takeOf(ticket: Ticket): string {
  return derivedKey(secretOf(ticket), SALT, TAKE_INFO).toString('base64url');
}

/** Opens the root key sealed for this ticket and this old address. */
export function openRoot(ticket: Ticket, sealed: string): string | null {
  const whole = decodeBase64url(sealed);
  if (whole === null || whole.length <= NONCE_BYTES + TAG_BYTES) {
    return null;
  }
  const nonce = whole.subarray(0, NONCE_BYTES);
  const hidden = whole.subarray(NONCE_BYTES, whole.length - TAG_BYTES);
  const tag = whole.subarray(whole.length - TAG_BYTES);
  try {
    const key = derivedKey(secretOf(ticket), SALT, WRAP_INFO);
    const decipher = createDecipheriv('chacha20-poly1305', key, nonce, {
      authTagLength: TAG_BYTES,
    });
    decipher.setAAD(Buffer.from(`${AAD_START}${ticket.from}`, 'utf8'), {
      plaintextLength: hidden.length,
    });
    decipher.setAuthTag(tag);
    const plain = Buffer.concat([decipher.update(hidden), decipher.final()]);
    return plain.length === SECRET_BYTES ? plain.toString('base64url') : null;
  } catch {
    return null;
  }
}

/** The name that tells one root key from another without giving it away. */
export function rootKeyName(root: string): string {
  const bytes = Buffer.from(root, 'base64url');
  return derivedKey(bytes, 'openmind', 'name of the root key', 16).toString('base64url');
}

/** A fresh claim of 32 random bytes. Only the old instance gets its hash. */
export function newClaim(world: World): string {
  return Buffer.from(world.random(SECRET_BYTES)).toString('base64url');
}

/** What the old instance stores instead of the claim. */
export function claimHash(claim: string): string {
  return createHash('sha256').update(claim, 'utf8').digest('base64url');
}
