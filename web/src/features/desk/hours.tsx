import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { dateText, dayIn, timeText } from '../../domain/days.ts';
import { fullName } from '../../domain/names.ts';
import type { Typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { ChoicesField, SelectField, TextField } from '../../parts/form.tsx';
import { can, useMe } from '../../parts/me.ts';
import type { Studio } from '../../parts/own-studios.tsx';
import { DAYS } from '../../parts/plan-fields.tsx';
import { Shown } from '../../parts/shown.tsx';
import { readSpan, SpanField } from '../../parts/span-field.tsx';
import { useOfficeOptions, useStaff } from '../../parts/staff.ts';
import { usePlatform } from '../../platform/platform.ts';
import { Select } from '../../ui/field.tsx';
import { Item, List, Note, Row, Section } from '../../ui/page.tsx';

type Line = Schemas['OpenHours'];
type Rules = Schemas['TimeRules'];
interface Whose {
  readonly studio: string;
  readonly person: string;
}

/** When people can be booked for private sessions. Everyone sets their own, and a planner all. */
export function Hours({ studio }: { studio: Studio }) {
  const texts = useMessages().rulesPage;
  const me = useMe();
  const { staff } = useStaff(studio.studio_id);
  const { options } = useOfficeOptions();
  const [picked, setPicked] = useState<string>();
  const plansAll = can(me, 'schedule.edit', studio.studio_id);
  const gives = (person: string): boolean =>
    options.some(({ option }) => option.staff.some(({ person_id }) => person_id === person));
  const own = staff.filter(
    ({ person_id }) => gives(person_id) && (plansAll || person_id === me?.person_id),
  );
  const one = own.find(({ person_id }) => person_id === picked) ?? own[0];
  return one === undefined ? null : (
    <Section title={texts.hours}>
      {own.length > 1 && (
        <Select
          key={one.person_id}
          name="hours_of"
          label={texts.hoursOf}
          value={one.person_id}
          choices={own.map((other) => [other.person_id, fullName(other)])}
          onPick={setPicked}
        />
      )}
      {own.length === 1 && one.person_id !== me?.person_id && (
        <p>
          {texts.hoursOf} {fullName(one)}
        </p>
      )}
      <HoursOf key={one.person_id} studio={studio} person={one.person_id} />
    </Section>
  );
}

function HoursOf({ studio, person }: { studio: Studio; person: string }) {
  const { now } = usePlatform();
  const today = dayIn(studio.time_zone, now());
  const whose = { studio: studio.studio_id, person };
  const reading = useRead('/api/v1/appointments/hours', {
    studio_id: whose.studio,
    person_id: person,
  });
  return (
    <Shown reading={reading}>
      {({ hours, rules, hours_version, rules_version }) => (
        <>
          <Lines whose={whose} hours={hours} version={hours_version} today={today} />
          <Row>
            <AddHours whose={whose} hours={hours} version={hours_version} today={today} />
            <HowBooked whose={whose} rules={rules} version={rules_version} />
          </Row>
        </>
      )}
    </Shown>
  );
}

const orderOf = ({ on, from }: Line): string =>
  on.type === 'every' ? `${DAYS.indexOf(on.weekday)} ${from}` : `9 ${on.day} ${from}`;

interface About {
  readonly whose: Whose;
  readonly hours: readonly Line[];
  readonly version: number;
  readonly today: string;
}

function Lines({ whose, hours, version, today }: About) {
  const messages = useMessages();
  const texts = messages.rulesPage;
  const language = useLanguage();
  const said = ({ on, from, until, open }: Line): string => {
    const day =
      on.type === 'every' ? messages.bookingPage.every[on.weekday] : dateText(on.day, language);
    const span = `${day}, ${timeText(from, language)} – ${timeText(until, language)}`;
    return open ? span : `${span} · ${texts.notFree}`;
  };
  const shown = hours
    .filter(({ on }) => on.type === 'every' || on.day >= today)
    .toSorted((one, other) => orderOf(one).localeCompare(orderOf(other)));
  return shown.length === 0 ? (
    <p>{texts.noHours}</p>
  ) : (
    <List>
      {shown.map((line) => (
        <Item
          key={said(line)}
          actions={
            <ActButton
              path="/api/v1/appointments/hours/set"
              input={{
                studio_id: whose.studio,
                person_id: whose.person,
                hours: hours.filter((one) => one !== line),
                version,
              }}
              said={`${messages.remove}: ${said(line)}`}
            >
              {messages.remove}
            </ActButton>
          }
        >
          {said(line)}
        </Item>
      ))}
    </List>
  );
}

const readLines = (typed: Typed, isWeekly: boolean): Line[] => {
  const span = {
    from: typed.text('hours.from'),
    until: typed.text('hours.until'),
    open: isWeekly || typed.text('open') !== 'no',
  };
  return isWeekly
    ? DAYS.filter((day) => typed.all('weekdays').includes(day)).map((weekday) => ({
        on: { type: 'every', weekday },
        ...span,
      }))
    : [{ on: { type: 'only', day: typed.text('day') }, ...span }];
};

function AddHours({ whose, hours, version, today }: About) {
  const messages = useMessages();
  const texts = messages.rulesPage;
  const [isWeekly, setIsWeekly] = useState(true);
  return (
    <OpenForm label={texts.addHours}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/appointments/hours/set"
          version={version}
          needs={() => [isWeekly ? 'weekdays' : 'day', 'hours.from', 'hours.until']}
          marks={{ hours: ['day'], 'hours.on': ['day'] }}
          read={(typed, opened) => ({
            studio_id: whose.studio,
            person_id: whose.person,
            version: opened,
            // What is over is let go of.
            hours: [
              ...hours.filter(({ on }) => on.type === 'every' || on.day >= today),
              ...readLines(typed, isWeekly),
            ],
          })}
          onDone={close}
          more={cancel}
        >
          <SelectField
            name="often"
            label={texts.when}
            value={isWeekly ? 'weekly' : 'once'}
            choices={[
              ['weekly', texts.everyWeek],
              ['once', texts.onlyOneDay],
            ]}
            onPick={(often) => {
              setIsWeekly(often === 'weekly');
            }}
          />
          {isWeekly ? (
            <ChoicesField
              name="weekdays"
              kind="any"
              label={texts.weekdays}
              chosen={[]}
              choices={DAYS.map((day) => [day, messages.schedulePage.weekdays[day]])}
            />
          ) : (
            <>
              <TextField name="day" type="date" label={texts.day} value={today} />
              <SelectField
                name="open"
                label={texts.kind}
                value="yes"
                choices={[
                  ['yes', texts.isOpen],
                  ['no', texts.isOff],
                ]}
              />
            </>
          )}
          <TextField name="hours.from" type="time" label={texts.from} value="09:00" />
          <TextField name="hours.until" type="time" label={texts.until} value="17:00" />
        </ActForm>
      )}
    </OpenForm>
  );
}

const STARTS = [5, 10, 15, 20, 30, 60] as const;
const NEW = ['at_once', 'ask_first', 'closed'] as const satisfies readonly Rules['new_clients'][];

const readRules = (typed: Typed): Rules => ({
  notice_minutes: readSpan(typed, 'rules.notice_minutes'),
  days_ahead: typed.number('rules.days_ahead'),
  start_every_minutes: typed.number('rules.start_every_minutes'),
  most_a_day: typed.maybe('rules.most_a_day') === null ? null : typed.number('rules.most_a_day'),
  gap_minutes: typed.number('rules.gap_minutes'),
  new_clients: NEW.find((one) => one === typed.text('rules.new_clients')) ?? 'at_once',
});

function HowBooked({ whose, rules, version }: { whose: Whose; rules: Rules; version: number }) {
  const messages = useMessages();
  const texts = messages.rulesPage;
  return (
    <OpenForm label={texts.howBooked}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/appointments/rules/set"
          version={version}
          wholes={['rules.notice_minutes', 'rules.days_ahead', 'rules.gap_minutes']}
          read={(typed, opened) => ({
            studio_id: whose.studio,
            person_id: whose.person,
            version: opened,
            rules: readRules(typed),
          })}
          onDone={close}
          more={cancel}
        >
          <Note>{texts.inEvery}</Note>
          <SpanField
            name="rules.notice_minutes"
            label={texts.notice}
            minutes={rules.notice_minutes}
          />
          <TextField
            name="rules.days_ahead"
            type="number"
            label={texts.ahead}
            value={rules.days_ahead}
          />
          <SelectField
            name="rules.start_every_minutes"
            label={texts.startEvery}
            value={String(rules.start_every_minutes)}
            choices={STARTS.map((one) => [String(one), texts.everyMinutes(one)])}
          />
          <TextField
            name="rules.most_a_day"
            type="number"
            label={texts.mostADay}
            hint={texts.mostADayHint}
            value={rules.most_a_day ?? ''}
          />
          <TextField
            name="rules.gap_minutes"
            type="number"
            label={`${texts.gap} (${texts.units.minutes})`}
            value={rules.gap_minutes}
          />
          <SelectField
            name="rules.new_clients"
            label={texts.newClients}
            value={rules.new_clients}
            choices={NEW.map((one) => [one, texts.newClientWays[one]])}
          />
        </ActForm>
      )}
    </OpenForm>
  );
}
