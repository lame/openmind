export interface RobotAsk {
  readonly siteKey: string;
  readonly place: HTMLElement;
  readonly language: string;
  readonly isDark: boolean;
  /** Each answer is good once, and for five minutes. `null`: there is none now. */
  readonly onAnswer: (answer: string | null) => void;
  readonly onFailed: () => void;
}

export interface RobotWidget {
  /** Asks for a new answer. */
  readonly again: () => void;
  readonly close: () => void;
}

export type OpenRobotCheck = (asked: RobotAsk, isTryOut: boolean) => Promise<RobotWidget | null>;

const SCRIPT = 'https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit';

interface TurnstileOptions {
  readonly sitekey: string;
  readonly language: string;
  readonly theme: 'dark' | 'light';
  readonly size: 'flexible';
  readonly action: string;
  readonly callback: (answer: string) => void;
  readonly 'expired-callback': () => void;
  readonly 'timeout-callback': () => void;
  readonly 'error-callback': () => boolean;
  readonly 'unsupported-callback': () => void;
}

interface TurnstileApi {
  readonly render: (place: HTMLElement, options: TurnstileOptions) => string;
  readonly reset: (id: string) => void;
  readonly remove: (id: string) => void;
}

declare global {
  interface Window {
    turnstile?: TurnstileApi | undefined;
  }
}

let loading: Promise<TurnstileApi | null> | null = null;

function failed(script: HTMLScriptElement, resolve: (api: TurnstileApi | null) => void): void {
  script.remove();
  loading = null;
  resolve(null);
}

/** One script for all, and a script that failed is taken away for the next call. */
function load(): Promise<TurnstileApi | null> {
  const known = window.turnstile;
  if (known !== undefined) {
    return Promise.resolve(known);
  }
  if (loading !== null) {
    return loading;
  }
  const script = document.createElement('script');
  loading = new Promise((resolve) => {
    script.addEventListener('load', () => {
      const api = window.turnstile;
      if (api === undefined) {
        failed(script, resolve);
      } else {
        resolve(api);
      }
    });
    script.addEventListener('error', () => {
      failed(script, resolve);
    });
    script.src = SCRIPT;
    script.async = true;
    document.head.append(script);
  });
  return loading;
}

export const turnstile = async (asked: RobotAsk): Promise<RobotWidget | null> => {
  const api = await load();
  if (api === null) {
    return null;
  }
  try {
    const id = api.render(asked.place, {
      sitekey: asked.siteKey,
      language: asked.language,
      theme: asked.isDark ? 'dark' : 'light',
      size: 'flexible',
      // Our server takes no answer that was given for anything else.
      action: 'pay',
      callback: (answer) => {
        asked.onAnswer(answer);
      },
      'expired-callback': () => {
        asked.onAnswer(null);
      },
      'timeout-callback': () => {
        asked.onAnswer(null);
      },
      'error-callback': () => {
        asked.onAnswer(null);
        asked.onFailed();
        return true;
      },
      'unsupported-callback': () => {
        asked.onAnswer(null);
        asked.onFailed();
      },
    });
    return {
      again: () => {
        asked.onAnswer(null);
        api.reset(id);
      },
      close: () => {
        api.remove(id);
      },
    };
  } catch {
    return null;
  }
};
