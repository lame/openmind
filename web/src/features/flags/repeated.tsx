import { type ReactNode, useRef, useState } from 'react';
import { useMessages } from '../../i18n/context.ts';
import { Button, Row, Stack } from '../../ui/page.tsx';

/**
 * Fields that come several times under the same names. Each one shows all of its fields, so what
 * stands at one place in every list belongs together.
 */
export function Repeated({
  first,
  least,
  most,
  title,
  add,
  children,
}: {
  /** How many there are when it opens. */
  first: number;
  least: number;
  most: number;
  title: (number: number) => string;
  add: string;
  /** Gets which one of the first it is, or a higher number for a new one. */
  children: (which: number) => ReactNode;
}) {
  const texts = useMessages().flagsPage;
  const [ones, setOnes] = useState(() => Array.from({ length: first }, (_, which) => which));
  const [next, setNext] = useState(first);
  const all = useRef<HTMLDivElement>(null);
  return (
    <div ref={all} tabIndex={-1}>
      <Stack>
        {ones.map((which, place) => (
          <div key={which} role="group" aria-label={title(place + 1)}>
            <Stack>
              <strong>{title(place + 1)}</strong>
              {children(which)}
              {ones.length > least && (
                <Row>
                  <Button
                    quiet
                    said={`${texts.remove}: ${title(place + 1)}`}
                    onPress={() => {
                      setOnes(ones.filter((one) => one !== which));
                      // The button that had the keyboard is gone.
                      all.current?.focus();
                    }}
                  >
                    {texts.remove}
                  </Button>
                </Row>
              )}
            </Stack>
          </div>
        ))}
        {ones.length < most && (
          <Row>
            <Button
              quiet
              onPress={() => {
                setOnes([...ones, next]);
                setNext(next + 1);
              }}
            >
              {add}
            </Button>
          </Row>
        )}
      </Stack>
    </div>
  );
}
