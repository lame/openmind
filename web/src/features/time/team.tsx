import { Link } from '@tanstack/react-router';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { dateText } from '../../domain/days.ts';
import { hoursTyped, minutesOf } from '../../domain/hours.ts';
import type { Typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { TextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Item, List, Note, Section } from '../../ui/page.tsx';
import { isOver, useHours, useLimits } from './facts.ts';
import type { Around } from './place.ts';
import { WeekSteps } from './week-steps.tsx';

/** The week of everyone who works here, and all weeks that wait for a yes. */
export function Team({ studioId, day, leads, go }: Around) {
  const texts = useMessages().timePage;
  return (
    <Shown reading={useRead('/api/v1/time-cards', { studio_id: studioId, day })}>
      {({ monday, today, items, waiting }) => (
        <>
          <Waiting studioId={studioId} waiting={waiting} />
          <WeekSteps monday={monday} today={today} go={go} />
          <Section title={texts.views.team}>
            <List>
              {items.map((one) => (
                <Member
                  key={one.person_id}
                  studioId={studioId}
                  monday={monday}
                  one={one}
                  leads={leads}
                />
              ))}
            </List>
          </Section>
        </>
      )}
    </Shown>
  );
}

function Waiting({
  studioId,
  waiting,
}: {
  studioId: string;
  waiting: readonly Schemas['WaitingWeek'][];
}) {
  const texts = useMessages().timePage;
  const language = useLanguage();
  return (
    <Section title={texts.waiting}>
      {waiting.length === 0 && <Note>{texts.nothingWaits}</Note>}
      <List>
        {waiting.map(({ person_id, person, monday }) => (
          <Item key={`${person_id} ${monday}`}>
            <Link to="/hours" search={{ studio: studioId, person: person_id, day: monday }}>
              {person}
            </Link>
            <Note>{texts.week(dateText(monday, language))}</Note>
          </Item>
        ))}
      </List>
    </Section>
  );
}

function Member({
  studioId,
  monday,
  one,
  leads,
}: {
  studioId: string;
  monday: string;
  one: Schemas['TimeCardSum'];
  leads: boolean;
}) {
  const texts = useMessages().timePage;
  const hours = useHours();
  const limits = useLimits()(one.limits);
  const { person_id, person, written_minutes: written, class_minutes: given, week } = one;
  const facts = [
    given === 0 ? hours(written) : texts.andClasses(hours(written), hours(given)),
    limits,
    isOver(one.limits, written + given) ? texts.tooLong : '',
    written === 0 && week.state === 'open' ? '' : texts.states[week.state],
  ];
  return (
    <Item
      actions={leads && <Limits studioId={studioId} personId={person_id} limits={one.limits} />}
    >
      <Link to="/hours" search={{ studio: studioId, person: person_id, day: monday }}>
        {person}
      </Link>
      <Note>{facts.filter((fact) => fact !== '').join(' · ')}</Note>
      {week.reason != null && <Note>{texts.because(week.reason)}</Note>}
    </Item>
  );
}

const FIELDS = ['usual_minutes', 'most_minutes'] as const;

/** Empty means that nobody says it. */
const misfits = (typed: Typed): string[] =>
  FIELDS.filter((name) => typed.text(name) !== '' && minutesOf(typed.text(name)) === null);

function Limits({
  studioId,
  personId,
  limits,
}: {
  studioId: string;
  personId: string;
  limits: Schemas['HourLimits'];
}) {
  const texts = useMessages().timePage;
  return (
    <OpenForm label={texts.setLimits}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/time-cards/limits"
          misfits={misfits}
          read={(typed) => ({
            studio_id: studioId,
            person_id: personId,
            limits: {
              usual_minutes: minutesOf(typed.text('usual_minutes')),
              most_minutes: minutesOf(typed.text('most_minutes')),
            },
          })}
          onDone={close}
          more={cancel}
        >
          <Note>{texts.limitsWhy}</Note>
          {FIELDS.map((name) => (
            <TextField
              key={name}
              name={name}
              label={texts.limitFields[name]}
              value={hoursTyped(limits[name])}
            />
          ))}
        </ActForm>
      )}
    </OpenForm>
  );
}
