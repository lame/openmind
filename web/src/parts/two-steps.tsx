import { type ReactNode, useEffect, useRef, useState } from 'react';
import { useMessages } from '../i18n/context.ts';
import { Button, Facts } from '../ui/page.tsx';

/** First a choice, then a look at what it does. Nothing is sent before the second. */
export function TwoSteps<T>({
  title,
  choose,
  sure,
}: {
  /** What is chosen, for whoever hears the page. */
  title: string;
  choose: (onPick: (chosen: T) => void) => ReactNode;
  /** Gets a button that goes back to the choice. */
  sure: (chosen: T, back: ReactNode) => ReactNode;
}) {
  const messages = useMessages();
  const [chosen, setChosen] = useState<T>();
  const [hasChosen, setHasChosen] = useState(false);
  return chosen === undefined ? (
    <Step key="choose" title={title} isNext={hasChosen}>
      {choose((one) => {
        setHasChosen(true);
        setChosen(() => one);
      })}
    </Step>
  ) : (
    <Step key="sure" title={messages.bookingPage.lookAgain} isNext>
      {sure(
        chosen,
        <Button
          quiet
          onPress={() => {
            setChosen(undefined);
          }}
        >
          {messages.bookingPage.chooseOther}
        </Button>,
      )}
    </Step>
  );
}

/** The button that led here is gone, so whoever uses a keyboard goes on from the top of the step. */
export function Step({
  title,
  isNext = true,
  children,
}: {
  title: string;
  isNext?: boolean;
  children: ReactNode;
}) {
  const place = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (isNext) {
      place.current?.focus();
    }
  }, [isNext]);
  return (
    <div ref={place} role="group" aria-label={title} tabIndex={-1}>
      {children}
    </div>
  );
}

/** What is booked now, and what comes in its place. */
export function OldAndNew({ old, next }: { old: string; next: string }) {
  const texts = useMessages().bookingPage;
  return (
    <Facts
      facts={[
        [texts.before, old],
        [texts.after, next],
      ]}
    />
  );
}
