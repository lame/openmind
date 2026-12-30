import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { clockText, momentText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { useOffer } from '../../parts/company.ts';
import { Shown } from '../../parts/shown.tsx';
import { Button, Item, List, Note, Section } from '../../ui/page.tsx';

/** What was changed, booked, bought and sent. It is long, so it comes when someone asks. */
export function HistoryOf({ person }: { person: string }) {
  const texts = useMessages().historyPage;
  const [isShown, setIsShown] = useState(false);
  return (
    <Section title={texts.title}>
      {isShown ? (
        <Before person={person} />
      ) : (
        <Button
          quiet
          onPress={() => {
            setIsShown(true);
          }}
        >
          {texts.show}
        </Button>
      )}
    </Section>
  );
}

/** One page of it, and the ones before it when they are asked for. */
function Before({ person, before }: { person: string; before?: string }) {
  const texts = useMessages().historyPage;
  const [goesOn, setGoesOn] = useState(false);
  return (
    <Shown
      reading={useRead('/api/v1/people/history', { person_id: person, before: before ?? null })}
    >
      {({ items, next }) => (
        <>
          {items.length === 0 && before === undefined && <p>{texts.none}</p>}
          <List>
            {items.map((line, place) => (
              <OneLine key={place} line={line} />
            ))}
          </List>
          {next != null && !goesOn && (
            <Button
              quiet
              onPress={() => {
                setGoesOn(true);
              }}
            >
              {texts.more}
            </Button>
          )}
          {next != null && goesOn && <Before person={person} before={next} />}
        </>
      )}
    </Shown>
  );
}

function OneLine({ line }: { line: Schemas['HistoryLine'] }) {
  const texts = useMessages().historyPage;
  const language = useLanguage();
  const { nameOf } = useOffer();
  const { at, what, by, by_program, session } = line;
  const facts = [
    session != null &&
      `${nameOf(session.service_id)}, ${clockText(session.time_zone, session.starts_at, language)}`,
    by != null && (by_program ? texts.byProgram(by) : by),
    momentText(at, language),
  ];
  return (
    <Item>
      {texts.kinds[what]}
      <Note>{facts.filter(Boolean).join(' · ')}</Note>
    </Item>
  );
}
