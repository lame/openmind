import { Link } from '@tanstack/react-router';
import { useState } from 'react';
import type { ReadInput, Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { dateText } from '../../domain/days.ts';
import { fullName } from '../../domain/names.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { Shown } from '../../parts/shown.tsx';
import { Button, Item, Note } from '../../ui/page.tsx';
import type { Around } from './facts.ts';
import { CountedUntil, ListHead, OnePage } from './parts.tsx';
import type { Behind } from './place.ts';

/** The clients behind one number. */
export function People({ around, who }: { around: Around; who: Behind }) {
  const texts = useMessages().reportsPage;
  const { place, asked } = around;
  const { service, instructor } = place;
  return (
    <>
      <ListHead around={around} title={texts.who[who]} />
      {around.missesSome && <Note>{texts.missesSome}</Note>}
      {service !== undefined && <OnlyOf id={service} from="by_service" around={around} />}
      {instructor !== undefined && <OnlyOf id={instructor} from="by_instructor" around={around} />}
      <Lines
        asked={{
          ...asked,
          number: who,
          ...(service !== undefined && { service_id: service }),
          ...(instructor !== undefined && { instructor_id: instructor }),
        }}
      />
    </>
  );
}

/** Whose or what these clients came to. The report has the name. */
function OnlyOf({
  id,
  from,
  around,
}: {
  id: string;
  from: 'by_service' | 'by_instructor';
  around: Around;
}) {
  const texts = useMessages().reportsPage;
  return (
    <Shown isQuiet reading={useRead('/api/v1/reports/attendance', around.asked)}>
      {(report) => {
        const name = report[from].find((one) => one.id === id)?.name;
        return name === undefined ? null : <p>{texts.onlyOf(name)}</p>;
      }}
    </Shown>
  );
}

type Asked = ReadInput<'/api/v1/reports/people'>[0];

/** One page of the list, and below it those that were asked for. */
function Lines({ asked, isNext = false }: { asked: Asked; isNext?: boolean }) {
  const texts = useMessages().reportsPage;
  const [isLonger, setIsLonger] = useState(false);
  return (
    <Shown reading={useRead('/api/v1/reports/people', asked)}>
      {({ items, has_more, counted_until }) => {
        const last = items.at(-1);
        const next = has_more ? last : undefined;
        return (
          <>
            {!isNext && <CountedUntil moment={counted_until} />}
            {last === undefined && <Note>{texts.nobody}</Note>}
            <OnePage isNext={isNext}>
              {items.map((line) => (
                <Line key={line.person_id} line={line} />
              ))}
            </OnePage>
            {next !== undefined && !isLonger && (
              <Button
                quiet
                onPress={() => {
                  setIsLonger(true);
                }}
              >
                {texts.more}
              </Button>
            )}
            {next !== undefined && isLonger && (
              <Lines
                isNext
                asked={{
                  ...asked,
                  after_day: next.on_day,
                  after_person_id: next.person_id,
                }}
              />
            )}
          </>
        );
      }}
    </Shown>
  );
}

function Line({ line }: { line: Schemas['ReportPerson'] }) {
  const texts = useMessages().reportsPage;
  const day = dateText(line.on_day, useLanguage());
  return (
    <Item>
      <Link to="/clients/$person" params={{ person: line.person_id }}>
        {fullName(line)}
      </Link>{' '}
      <span>{line.times === 1 ? day : `${texts.times(line.times)}, ${texts.lastOn(day)}`}</span>
    </Item>
  );
}
