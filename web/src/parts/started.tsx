import { useLocation, useNavigate } from '@tanstack/react-router';
import type { ReactNode } from 'react';
import type { Procedure } from '../api/started.ts';
import { useRead } from '../api/hooks.ts';
import { useMessages } from '../i18n/context.ts';
import { Badge } from '../ui/page.tsx';
import { OpenForm } from './act.tsx';
import { StepByStep, type Steps } from './steps.tsx';

/** In an address, it opens the form that was begun, where it is about the same. */
export const goOnWith = ({ procedure, about }: { procedure: Procedure; about: string }): string =>
  ['go-on', procedure, about].filter((part) => part !== '').join('-');

/** A button that opens a long form for something new, and says whether it was begun before. */
export function StartForm({
  procedure,
  about = '',
  titles,
  children,
  ...facts
}: {
  procedure: Procedure;
  about?: string;
  /** Of its steps. */
  titles: readonly string[];
  label: string;
  title?: string;
  children: (steps: Steps, close: () => void, cancel: ReactNode) => ReactNode;
}) {
  const texts = useMessages().steps;
  const { hash } = useLocation();
  const navigate = useNavigate();
  const isAsked = hash === goOnWith({ procedure, about });
  const { outcome } = useRead('/api/v1/started');
  const isBegun =
    outcome?.type === 'ok' &&
    outcome.value.items.some((one) => one.procedure === procedure && one.about === about);
  return (
    <>
      <OpenForm
        {...facts}
        isOpenAtFirst={isAsked}
        onClose={() => {
          if (isAsked) {
            // Or the address would open a new one when the page is loaded again.
            void navigate({ to: '.', search: true, hash: '', replace: true, resetScroll: false });
          }
        }}
      >
        {(close, cancel) => (
          <StepByStep procedure={procedure} about={about} titles={titles} onClose={close}>
            {(steps) => children(steps, close, cancel)}
          </StepByStep>
        )}
      </OpenForm>
      {isBegun && <Badge>{texts.begun}</Badge>}
    </>
  );
}
