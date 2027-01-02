import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { dateText, dayIn, dayText, later, timeText } from '../../domain/days.ts';
import { fullName } from '../../domain/names.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { TextField } from '../../parts/form.tsx';
import type { Studio } from '../../parts/own-studios.tsx';
import { Shown } from '../../parts/shown.tsx';
import { useOfficeOptions, useStaff } from '../../parts/staff.ts';
import { usePlatform } from '../../platform/platform.ts';
import { Item, List, Note, Row, Section, Stack } from '../../ui/page.tsx';
import { PrivateFor } from '../../parts/private-fields.tsx';

type Standing = Schemas['StandingTimeInfo'];
type Started = Schemas['StandingTimeStarted'];

/** Private sessions that come back each week at the same time. */
export function StandingTimes({ studio, worksDesk }: { studio: Studio; worksDesk: boolean }) {
  const texts = useMessages().deskPage;
  const { studio_id } = studio;
  return (
    <Section title={texts.standing}>
      <Shown reading={useRead('/api/v1/appointments/standing', { studio_id })}>
        {({ items }) =>
          items.length === 0 ? (
            <p>{texts.noStanding}</p>
          ) : (
            <List>
              {items.map((one) => (
                <OneTime key={one.standing_id} studio={studio} one={one} />
              ))}
            </List>
          )
        }
      </Shown>
      {worksDesk && (
        <Row>
          <Start studio={studio} />
        </Row>
      )}
    </Section>
  );
}

function OneTime({ studio, one }: { studio: Studio; one: Standing }) {
  const messages = useMessages();
  const texts = messages.deskPage;
  const { bookingPage } = messages;
  const language = useLanguage();
  const { nameOf } = useOfficeOptions();
  const { nameOf: nameOfStaff } = useStaff(studio.studio_id);
  const weekday = bookingPage.every[one.weekday];
  const instructor = nameOfStaff(one.instructor_id);
  const when = bookingPage.at(
    one.every_weeks === 1 ? weekday : bookingPage.everyWeeks(weekday, one.every_weeks),
    timeText(one.time, language),
  );
  const facts = [
    when,
    nameOf(one.appointment_option_id),
    instructor && texts.withName(instructor),
    one.until == null ? undefined : bookingPage.until(dateText(one.until, language)),
  ];
  return (
    <Item actions={<End studio={studio} one={one} />}>
      <strong>{fullName(one)}</strong>
      <Note>{facts.filter(Boolean).join(' · ')}</Note>
    </Item>
  );
}

function End({ studio, one }: { studio: Studio; one: Standing }) {
  const texts = useMessages().deskPage;
  const { now } = usePlatform();
  return (
    <OpenForm label={texts.end} said={`${texts.end}: ${fullName(one)}`} title={fullName(one)}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/appointments/standing/end"
          submit={texts.end}
          version={one.version}
          read={(typed, opened) => ({
            studio_id: studio.studio_id,
            standing_id: one.standing_id,
            last_day: typed.text('last_day'),
            version: opened,
          })}
          onDone={close}
          more={cancel}
        >
          <TextField
            name="last_day"
            type="date"
            label={texts.lastDay}
            value={dayIn(studio.time_zone, now())}
          />
        </ActForm>
      )}
    </OpenForm>
  );
}

function Start({ studio }: { studio: Studio }) {
  const texts = useMessages().deskPage;
  return (
    <OpenForm label={texts.startStanding} isShow>
      {(_, cancel) => <StartForm studio={studio} cancel={cancel} />}
    </OpenForm>
  );
}

/** It stays open afterwards, because it says on which days the time was not free. */
function StartForm({ studio, cancel }: { studio: Studio; cancel: ReactNode }) {
  const texts = useMessages().deskPage;
  const language = useLanguage();
  const { now } = usePlatform();
  const [started, setStarted] = useState<Started>();
  if (started !== undefined) {
    const days = started.not_free.map((day) => dayText(day, language)).join(' · ');
    return (
      <Stack>
        <p role="status">
          {texts.started(started.sessions)} {days !== '' && texts.notFree(days)}
        </p>
        <Row>{cancel}</Row>
      </Stack>
    );
  }
  return (
    <PrivateFor studio={studio} cancel={cancel}>
      {({ read, fields, other }) => (
        <ActForm
          path="/api/v1/appointments/standing/start"
          submit={texts.start}
          read={(typed) => ({
            ...read(typed),
            from: typed.text('from'),
            time: typed.text('time'),
            every_weeks: typed.number('every_weeks'),
            until: typed.maybe('until'),
          })}
          onDone={setStarted}
          more={other}
        >
          {fields}
          <TextField
            name="from"
            type="date"
            label={texts.from}
            value={later(dayIn(studio.time_zone, now()), 1)}
          />
          <TextField name="time" type="time" label={texts.time} value="09:00" />
          <TextField name="every_weeks" type="number" label={texts.weeks} value={1} />
          <TextField name="until" type="date" label={texts.until} hint={texts.untilHint} />
        </ActForm>
      )}
    </PrivateFor>
  );
}
