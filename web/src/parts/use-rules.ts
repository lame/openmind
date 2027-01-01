import { useEffect, useRef } from 'react';
import type { ActInput, ActPath } from '../api/client.ts';
import { type Found, hold, type Rules } from '../domain/rules/rules.ts';
import type { Typed } from '../domain/typed.ts';
import type { Check } from './live-check.ts';

let loading: Promise<Rules | null> | undefined;

/** They come once a form is there. Without them, the server says what is wrong. */
function loadRules(): Promise<Rules | null> {
  loading ??= import('../domain/rules/generated.ts').then(
    ({ rules }) => rules,
    () => {
      // The next form asks again.
      loading = undefined;
      return null;
    },
  );
  return loading;
}

/** Holds what a form would send against what the server takes for this action. */
export function useRules<Path extends ActPath>(
  path: Path,
  /** Only what is asked for here. The rest is not looked at. */
  read: (typed: Typed) => Partial<ActInput<Path>>,
): Check {
  const rules = useRef<Rules | null>(null);
  useEffect(() => {
    let isThere = true;
    void loadRules().then((loaded) => {
      if (isThere) {
        rules.current = loaded;
      }
    });
    return () => {
      isThere = false;
    };
  }, []);
  return (typed) => {
    const rule = rules.current?.paths[path];
    if (rules.current === null || rule === undefined) {
      return [];
    }
    try {
      return hold(rules.current, rule, read(typed));
    } catch {
      // Some forms can't be read while something is missing, and that is said already.
      return [];
    }
  };
}

/** A mistake that the form knows of by itself. */
export const found = (field: string, code: Found['code'], text?: string): Found => ({
  field,
  exact: field,
  code,
  text,
  isOwn: true,
});
