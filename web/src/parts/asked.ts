import { useLocation, useNavigate } from '@tanstack/react-router';

/** What a page can be asked to open at once, by `?do=` in its address. */
export const DOES = ['add'] as const;
export type Does = (typeof DOES)[number];

export const readDoes = (search: Record<string, unknown>): { do?: Does | undefined } => {
  const does = DOES.find((one) => one === search['do']);
  return does === undefined ? {} : { do: does };
};

/** Something that opens when the address asks for it. */
export interface Asked {
  readonly isAsked: boolean;
  /** Once it is closed, so that going back to this page does not open it again. */
  readonly onClosed: () => void;
}

/**
 * Whether the address of this page asks for it. A favorite or a link can lead right into a form that
 * way, and the page under it is where one is once the form is closed.
 */
export function useAsked(what: Does): Asked {
  const navigate = useNavigate();
  const { search } = useLocation();
  const isAsked = readDoes(search).do === what;
  return {
    isAsked,
    onClosed: () => {
      if (isAsked) {
        void navigate({
          to: '.',
          search: (all: object) => ({ ...all, do: undefined }),
          replace: true,
        });
      }
    },
  };
}
