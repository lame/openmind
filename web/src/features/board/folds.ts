import { useState } from 'react';
import { usePlatform } from '../../platform/platform.ts';

type Folds = Readonly<Record<string, boolean>>;

function read(text: string | null): Folds {
  try {
    const known: unknown = JSON.parse(text ?? '{}');
    return Object.fromEntries(
      Object.entries(known ?? {}).filter(
        (one): one is [string, boolean] => typeof one[1] === 'boolean',
      ),
    );
  } catch {
    return {};
  }
}

/** Which rows someone opened or closed. This device remembers it, but not what they fold while they
 * look for something: then every row with something in it is open at first. */
export function useFolds(
  studioId: string,
  looksFor: string,
): readonly [folds: Folds, fold: (rows: readonly string[], isOpen: boolean) => void] {
  const { remembered } = usePlatform();
  const name = `board rows ${studioId}`;
  const [usual, setUsual] = useState(() => read(remembered.get(name)));
  const [now, setNow] = useState<{ looksFor: string; folds: Folds }>({
    looksFor,
    folds: {},
  });
  const isUsual = looksFor === '';
  const folds = isUsual ? usual : now.looksFor === looksFor ? now.folds : {};
  return [
    folds,
    (rows, isOpen) => {
      const next = {
        ...folds,
        ...Object.fromEntries(rows.map((row) => [row, isOpen])),
      };
      if (isUsual) {
        setUsual(next);
        remembered.set(name, JSON.stringify(next));
      } else {
        setNow({ looksFor, folds: next });
      }
    },
  ];
}
