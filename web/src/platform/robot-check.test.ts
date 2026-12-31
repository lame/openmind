// @vitest-environment happy-dom
import { beforeEach, expect, it, vi } from 'vitest';
import type { RobotAsk, RobotWidget } from './robot-check.ts';

type Api = NonNullable<Window['turnstile']>;
type Options = Parameters<Api['render']>[1];

beforeEach(() => {
  vi.resetModules();
  vi.restoreAllMocks();
  document.head.replaceChildren();
  delete window.turnstile;
});

function asked(): {
  readonly ask: RobotAsk;
  readonly onAnswer: ReturnType<typeof vi.fn<(answer: string | null) => void>>;
  readonly onFailed: ReturnType<typeof vi.fn<() => void>>;
} {
  const onAnswer = vi.fn<(answer: string | null) => void>();
  const onFailed = vi.fn<() => void>();
  const ask: RobotAsk = {
    siteKey: 'site_1',
    place: document.createElement('div'),
    language: 'es',
    isDark: true,
    onAnswer,
    onFailed,
  };
  return { ask, onAnswer, onFailed };
}

function fake() {
  const seen: { place: HTMLElement; options: Options }[] = [];
  const render = vi.fn((place: HTMLElement, options: Options) => {
    seen.push({ place, options });
    return 'widget_1';
  });
  const reset = vi.fn();
  const remove = vi.fn();
  const api: Api = { render, reset, remove };
  window.turnstile = api;
  return { seen, reset, remove };
}

it('renders one widget, and says what its callbacks say', async () => {
  const { seen, reset, remove } = fake();
  const { turnstile } = await import('./robot-check.ts');
  const { ask, onAnswer, onFailed } = asked();
  const widget: RobotWidget | null = await turnstile(ask);
  expect(seen).toHaveLength(1);
  const [first] = seen;
  expect(first?.place).toBe(ask.place);
  expect(first?.options).toMatchObject({
    sitekey: 'site_1',
    language: 'es',
    theme: 'dark',
    size: 'flexible',
    action: 'pay',
  });
  const options = first?.options;
  options?.callback('answer_1');
  expect(onAnswer).toHaveBeenLastCalledWith('answer_1');
  options?.['expired-callback']();
  expect(onAnswer).toHaveBeenLastCalledWith(null);
  options?.['timeout-callback']();
  expect(onAnswer).toHaveBeenLastCalledWith(null);
  onAnswer.mockClear();
  expect(options?.['error-callback']()).toBe(true);
  expect(onAnswer).toHaveBeenCalledWith(null);
  expect(onFailed).toHaveBeenCalledOnce();

  widget?.again();
  expect(onAnswer).toHaveBeenLastCalledWith(null);
  expect(reset).toHaveBeenCalledWith('widget_1');
  widget?.close();
  expect(remove).toHaveBeenCalledWith('widget_1');
});

it('says when the browser is too old for the check', async () => {
  const { seen } = fake();
  const { turnstile } = await import('./robot-check.ts');
  const { ask, onFailed } = asked();
  await turnstile(ask);
  seen[0]?.options['unsupported-callback']();
  expect(onFailed).toHaveBeenCalledOnce();
});

it('loads the script once for all, and takes a failed one away', async () => {
  const appended: HTMLScriptElement[] = [];
  vi.spyOn(document.head, 'append').mockImplementation((...nodes: (Node | string)[]) => {
    for (const node of nodes) {
      if (node instanceof HTMLScriptElement) {
        appended.push(node);
      }
    }
  });
  const { turnstile } = await import('./robot-check.ts');
  const { ask } = asked();
  const first = turnstile(ask);
  const second = turnstile(ask);
  expect(appended).toHaveLength(1);
  const [script] = appended;
  if (script === undefined) {
    throw new Error('the script was not added');
  }
  const remove = vi.spyOn(script, 'remove');
  script.dispatchEvent(new Event('error'));
  expect(await first).toBeNull();
  expect(await second).toBeNull();
  expect(remove).toHaveBeenCalledOnce();

  const third = turnstile(ask);
  expect(appended).toHaveLength(2);
  const next = appended[1];
  fake();
  next?.dispatchEvent(new Event('load'));
  expect(await third).not.toBeNull();
});
