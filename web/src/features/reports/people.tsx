import { Link } from '@tanstack/react-router';
import { useEffect, useRef, useState } from 'react';
import type { ReadInput, Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { dateText } from '../../domain/days.ts';
import { fullName } from '../../domain/names.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { Shown } from '../../parts/shown.tsx';
import { Button, Item, List, Note } from '../../ui/page.tsx';
import type { Around } from './facts.ts';
import { useSpan } from './parts.tsx';
import { type Behind, tidy } from './place.ts';

/** The clients behind one number. */
export function People({ around, who }: { around: Around; who: Behind }) {
  const texts = useMessages().reportsPage;
  const span = useSpan();
  const { place, days, asked } = around;
  const { service, instructor } = place;
  const title = useRef<HTMLHeadingElement>(null);
  // The link that led here is gone, and with it the place of the keyboard.
  useEffect(() => {
    title.current?.focus();
  }, []);
  return (
    <>
      <Link
        to="/reports"
        search={tidy({
          ...place,
          who: undefined,
          service: undefined,
          instructor: undefined,
        })}
      >
        {texts.back}
      </Link>
      <h2 ref={title} tabIndex={-1}>
        {texts.who[who]}
      </h2>
      <Note>{span(days)}</Note>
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

type Person = Schemas['ReportPerson'];
type Asked = ReadInput<'/api/v1/reports/people'>[0];

/** One page of the list, and below it those that were asked for. */
function Lines({ asked, isNext = false }: { asked: Asked; isNext?: boolean }) {
  const texts = useMessages().reportsPage;
  const [isLonger, setIsLonger] = useState(false);
  return (
    <Shown reading={useRead('/api/v1/reports/people', asked)}>
      {({ items, has_more }) => {
        const last = items.at(-1);
        const next = has_more ? last : undefined;
        return (
          <>
            {last === undefined && <Note>{texts.nobody}</Note>}
            <Names lines={items} isNext={isNext} />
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

function Names({ lines, isNext }: { lines: readonly Person[]; isNext: boolean }) {
  const list = useRef<HTMLDivElement>(null);
  // The button that asked for more is gone, and with it the place of the keyboard.
  useEffect(() => {
    if (isNext) {
      list.current?.querySelector('a')?.focus();
    }
  }, [isNext]);
  return (
    <div ref={list}>
      <List>
        {lines.map((line) => (
          <Line key={line.person_id} line={line} />
        ))}
      </List>
    </div>
  );
}

function Line({ line }: { line: Person }) {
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
