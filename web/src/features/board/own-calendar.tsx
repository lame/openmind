import type { ReactNode } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { timeText, weekdayText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { ConnectApp, ConnectionTrouble, DisconnectApp } from '../../parts/connection.tsx';
import { ChoicesField, TextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Note, Row, Section } from '../../ui/page.tsx';

type Mine = Schemas['MyCalendar'];
type Hours = Schemas['WorkHours'];

const APP = 'own_calendar';
/** From Monday, as the server counts them. */
const DAYS = [1, 2, 3, 4, 5, 6, 7] as const;

/** Times for the reader's tasks, in a calendar of their own account. */
export function OwnCalendar() {
  const texts = useMessages().boardPage;
  return (
    <Section title={texts.ownCalendar}>
      <Note>{texts.ownCalendarWhy}</Note>
      <Shown isQuiet reading={useRead('/api/v1/me/calendar')}>
        {(mine) => (
          <>
            <State mine={mine} />
            <WhenHours hours={mine.hours} />
            <Row>
              <Ways mine={mine} />
              <OpenForm label={texts.changeHours}>
                {(close, cancel) => <HoursForm hours={mine.hours} onDone={close} cancel={cancel} />}
              </OpenForm>
            </Row>
          </>
        )}
      </Shown>
    </Section>
  );
}

function State({ mine: { connection, registered } }: { mine: Mine }) {
  const { boardPage: texts, connectionsPage: words } = useMessages();
  if (connection == null) {
    return registered ? null : <Note>{texts.ownNeedsApp}</Note>;
  }
  const { account, last_ok_at: lastOk, trouble } = connection;
  return (
    <>
      <p>{words.account(account)}</p>
      {trouble == null ? (
        lastOk == null && <Note>{words.begins}</Note>
      ) : (
        <ConnectionTrouble app={APP} trouble={trouble} lastOk={lastOk} />
      )}
    </>
  );
}

function Ways({ mine: { connection, registered } }: { mine: Mine }) {
  const texts = useMessages().boardPage;
  const isFirst = connection == null;
  const canConnect = isFirst || connection.state !== 'working' || connection.newer_version;
  return (
    <>
      {registered && canConnect && (
        <ConnectApp
          app={APP}
          from="week"
          label={isFirst ? texts.connectOwn : texts.connectOwnAgain}
        />
      )}
      {!isFirst && (
        <DisconnectApp name="Google Calendar" provider="google" id={connection.connection_id} />
      )}
    </>
  );
}

function WhenHours({ hours: { days, from, until } }: { hours: Hours }) {
  const texts = useMessages().boardPage;
  const language = useLanguage();
  const names = new Intl.ListFormat(language).format(
    days.toSorted((one, other) => one - other).map((day) => weekdayText(day, language)),
  );
  return (
    <p>
      {texts.ownHours(names, timeText(short(from), language), timeText(short(until), language))}
    </p>
  );
}

/** Without the seconds that the server says. */
const short = (time: string): string => time.slice(0, 5);

function HoursForm({
  hours: { days, from, until },
  onDone,
  cancel,
}: {
  hours: Hours;
  onDone: () => void;
  cancel: ReactNode;
}) {
  const texts = useMessages().boardPage;
  const language = useLanguage();
  return (
    <ActForm
      path="/api/v1/me/work-hours/set"
      needs={() => ['days', 'from', 'until']}
      read={(typed) => ({
        hours: {
          days: typed.all('days').map(Number),
          from: typed.text('from'),
          until: typed.text('until'),
        },
      })}
      onDone={onDone}
      more={cancel}
    >
      <ChoicesField
        name="days"
        kind="any"
        label={texts.hoursDays}
        chosen={days.map(String)}
        choices={DAYS.map((day) => [String(day), weekdayText(day, language)])}
      />
      <TextField name="from" type="time" label={texts.hoursFrom} value={short(from)} />
      <TextField name="until" type="time" label={texts.hoursUntil} value={short(until)} />
    </ActForm>
  );
}
