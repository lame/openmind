import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { Window } from 'happy-dom';
import { afterEach, describe, expect, it } from 'vitest';
import { SETUP_ALPHABET } from './secrets.ts';

const PAGE = readFileSync(new URL('../page/keys.html', import.meta.url), 'utf8');
const REPOSITORY = 'https://github.com/harbour-yoga/openmind-deploy';
const MARKER = '<meta name="openmind-repository" content="">';
const windows: Window[] = [];

afterEach(() => {
  for (const window of windows) {
    window.close();
  }
  windows.length = 0;
});

function group(text: string, pattern: RegExp): string {
  const match = pattern.exec(text);
  const value = match?.[1];
  if (value === undefined) {
    throw new Error(`The test pattern ${String(pattern)} did not match.`);
  }
  return value;
}

function hash(text: string): string {
  return createHash('sha256').update(text).digest('base64');
}

async function loadPage(html: string, hasCrypto = true): Promise<Window> {
  const window = new Window({
    url: 'https://book.example.com/keys.html',
    settings: {
      enableJavaScriptEvaluation: true,
      suppressInsecureJavaScriptEnvironmentWarning: true,
    },
  });
  windows.push(window);
  if (!hasCrypto) {
    Object.defineProperty(window, 'crypto', { value: {}, configurable: true });
  }
  window.document.write(html);
  await window.happyDOM.waitUntilComplete();
  return window;
}

function withRepository(): string {
  return PAGE.replace(MARKER, `<meta name="openmind-repository" content="${REPOSITORY}">`);
}

function inputValue(window: Window, id: string): string {
  const element = window.document.getElementById(id);
  if (!(element instanceof window.HTMLInputElement)) {
    throw new Error(`The test input ${id} is missing.`);
  }
  return element.value;
}

function checkbox(window: Window, id: string): InstanceType<Window['HTMLInputElement']> {
  const element = window.document.getElementById(id);
  if (!(element instanceof window.HTMLInputElement)) {
    throw new Error(`The test checkbox ${id} is missing.`);
  }
  return element;
}

function click(window: Window, id: string): void {
  const element = window.document.getElementById(id);
  if (!(element instanceof window.HTMLElement)) {
    throw new Error(`The test button ${id} is missing.`);
  }
  element.click();
}

function hidden(window: Window, id: string): boolean {
  const element = window.document.getElementById(id);
  if (element === null) {
    throw new Error(`The test element ${id} is missing.`);
  }
  return element.hasAttribute('hidden');
}

function linkIn(window: Window) {
  return window.document.querySelector('#go-on a');
}

describe('the keys page', () => {
  it('has a content policy whose hashes match its script and style', () => {
    const policy = group(PAGE, /<meta http-equiv="Content-Security-Policy" content="([^"]*)">/u);
    const script = group(PAGE, /<script>([\s\S]*?)<\/script>/u);
    const style = group(PAGE, /<style>([\s\S]*?)<\/style>/u);
    expect(policy).toBe(
      `default-src 'none'; script-src 'sha256-${hash(script)}'; style-src 'sha256-${hash(style)}'; base-uri 'none'; form-action 'none'`,
    );
    expect(PAGE).toContain('<meta name="referrer" content="no-referrer">');
    expect(PAGE).not.toContain('name="robots"');
  });

  it('sends nothing, stores nothing and explains what a bad page could do', () => {
    const addresses = PAGE.match(/https?:\/\/[^\s"'<>)]*/gu) ?? [];
    expect(addresses.length).toBeGreaterThan(0);
    expect(
      addresses.every((address) => address.startsWith('https://deploy.workers.cloudflare.com/')),
    ).toBe(true);
    expect(PAGE).not.toMatch(/localStorage|sessionStorage|indexedDB|document\.cookie/u);
    expect(PAGE).toContain('<noscript>');
    expect(PAGE).toContain('Nothing is sent anywhere');
    expect(PAGE).toContain('without an internet connection');
    expect(PAGE).toContain('could keep the secrets');
    expect(PAGE.match(/<h1>/gu)).toHaveLength(1);
    expect(PAGE).toContain('aria-live="polite"');
  });

  it('makes a 43 character root secret and a grouped set-up code from SETUP_ALPHABET', async () => {
    const first = await loadPage(PAGE);
    const root = inputValue(first, 'root-secret');
    const code = inputValue(first, 'setup-code');
    expect(root).toMatch(/^[A-Za-z0-9_-]{43}$/u);
    expect(Buffer.from(root, 'base64url')).toHaveLength(32);
    expect(Buffer.from(root, 'base64url').toString('base64url')).toBe(root);
    expect(code).toMatch(/^[a-z2-9]{4}(?:-[a-z2-9]{4}){5}$/u);
    const letters = code.split('-').join('');
    expect(letters).toHaveLength(24);
    expect(letters.length).toBeGreaterThanOrEqual(16);
    for (const letter of letters) {
      expect(SETUP_ALPHABET.includes(letter)).toBe(true);
    }
    expect(group(PAGE, /var ALPHABET = '([^']+)';/u)).toBe(SETUP_ALPHABET);
    expect(first.document.getElementById('sheet-root-secret')?.textContent).toBe(root);
    expect(first.document.getElementById('sheet-date')?.textContent).toMatch(
      /^\d{4}-\d{2}-\d{2}$/u,
    );
    expect(first.localStorage.length).toBe(0);
    expect(first.sessionStorage.length).toBe(0);

    click(first, 'copy-root');
    await new Promise<void>((resolve) => {
      setTimeout(resolve, 0);
    });
    expect(first.document.getElementById('copy-status')?.textContent).toBe('Copied');

    const second = await loadPage(PAGE);
    expect(inputValue(second, 'root-secret')).not.toBe(root);
    expect(inputValue(second, 'setup-code')).not.toBe(code);
  });

  it('shows the deploy link only after the tick and only with a repository', async () => {
    const page = await loadPage(withRepository());
    expect(linkIn(page)).toBeNull();
    const saved = checkbox(page, 'saved-sheet');
    saved.checked = true;
    saved.dispatchEvent(new page.Event('change'));
    const link = linkIn(page);
    expect(link).not.toBeNull();
    expect(link?.getAttribute('href')).toBe(
      `https://deploy.workers.cloudflare.com/?url=${encodeURIComponent(REPOSITORY)}`,
    );
    expect(link?.textContent).toBe('Go on to Cloudflare');
    saved.checked = false;
    saved.dispatchEvent(new page.Event('change'));
    expect(linkIn(page)).toBeNull();
    expect(hidden(page, 'go-on')).toBe(true);

    const bare = await loadPage(PAGE);
    const bareSaved = checkbox(bare, 'saved-sheet');
    bareSaved.checked = true;
    bareSaved.dispatchEvent(new bare.Event('change'));
    expect(linkIn(bare)).toBeNull();
    expect(hidden(bare, 'go-on')).toBe(true);
  });

  it('asks inline before making new ones and keeps the old ones on no', async () => {
    const page = await loadPage(withRepository());
    const root = inputValue(page, 'root-secret');
    click(page, 'make-new');
    expect(hidden(page, 'confirm-new')).toBe(false);
    expect(inputValue(page, 'root-secret')).toBe(root);
    click(page, 'no-new');
    expect(hidden(page, 'confirm-new')).toBe(true);
    expect(inputValue(page, 'root-secret')).toBe(root);

    const saved = checkbox(page, 'saved-sheet');
    saved.checked = true;
    saved.dispatchEvent(new page.Event('change'));
    click(page, 'make-new');
    click(page, 'yes-new');
    expect(hidden(page, 'confirm-new')).toBe(true);
    expect(inputValue(page, 'root-secret')).not.toBe(root);
    expect(saved.checked).toBe(false);
    expect(linkIn(page)).toBeNull();
  });

  it('says so when there is no crypto or no script', async () => {
    const page = await loadPage(PAGE, false);
    expect(hidden(page, 'no-crypto')).toBe(false);
    expect(inputValue(page, 'root-secret')).toBe('');
    const makeNew = page.document.getElementById('make-new');
    expect(makeNew?.hasAttribute('disabled')).toBe(true);
    expect(PAGE).toContain('needs JavaScript to make the secrets');
  });
});
