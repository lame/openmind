import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { csvOf } from '../../domain/csv.ts';
import { dateText, later } from '../../domain/days.ts';
import { hoursAsNumber, lengthText } from '../../domain/hours.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { SelectField, TextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Button, Note, Row, Stack } from '../../ui/page.tsx';
import { Table } from '../../ui/table.tsx';
import { sumOf } from './facts.ts';
import type { Around } from './place.ts';

type Period = Schemas['PayPeriod'];
type Line = Schemas['PayLine'];

/** What to pay in one pay period, and a file with it for whoever does. */
export function PayHours({ studioId, day, leads, go }: Around) {
  const texts = useMessages().timePage;
  return (
    <Shown
      reading={useRead('/api/v1/time-cards', {
        studio_id: studioId,
        day: null,
      })}
    >
      {({ today, monday, pay_period: period }) => (
        <>
          {period == null ? (
            <p>{texts.noPeriod}</p>
          ) : (
            <OnePeriod studioId={studioId} day={day ?? today} go={go} />
          )}
          {leads && (
            <Row>
              <SetPeriod
                studioId={studioId}
                period={period ?? { first_monday: monday, weeks: 2 }}
              />
            </Row>
          )}
        </>
      )}
    </Shown>
  );
}

function OnePeriod({ studioId, day, go }: Pick<Around, 'studioId' | 'go'> & { day: string }) {
  const texts = useMessages().timePage;
  const language = useLanguage();
  return (
    <Shown
      reading={useRead('/api/v1/time-cards/pay-hours', {
        studio_id: studioId,
        day,
      })}
    >
      {(hours) => (
        <>
          <h2>{texts.span(dateText(hours.from, language), dateText(hours.until, language))}</h2>
          <Row>
            <Button
              quiet
              onPress={() => {
                go({ day: later(hours.from, -1) });
              }}
            >
              {texts.earlierPeriod}
            </Button>
            <Button
              quiet
              onPress={() => {
                go({ day: later(hours.until, 1) });
              }}
            >
              {texts.laterPeriod}
            </Button>
          </Row>
          {hours.lines.length === 0 ? <p>{texts.nothingToPay}</p> : <People hours={hours} />}
        </>
      )}
    </Shown>
  );
}

const minutesOfState = (lines: readonly Line[], isApproved: boolean): number =>
  sumOf(lines.filter(({ state }) => (state === 'approved') === isApproved));

/** The table as a file. Hours have a point in it in every language, so that programs can read it. */
const fileOf = (lines: readonly Line[], texts: Messages['timePage']): string =>
  csvOf([
    texts.fileHeads,
    ...lines.map(({ person, day, task, note, minutes, state }) => [
      person,
      day,
      task ?? '',
      note,
      hoursAsNumber(minutes),
      String(minutes),
      texts.states[state],
    ]),
  ]);

function People({ hours: { from, until, lines } }: { hours: Schemas['PayHours'] }) {
  const texts = useMessages().timePage;
  const { saveText } = usePlatform();
  const people = [...new Map(lines.map((line) => [line.person_id, line.person]))];
  const isMissing = lines.some(({ state }) => state !== 'approved');
  return (
    <Stack>
      {isMissing && <Note>{texts.notAll}</Note>}
      <Table
        heads={[texts.person, texts.states.approved, texts.notApproved]}
        rows={people.map(([id, name]) => {
          const own = lines.filter(({ person_id }) => person_id === id);
          return {
            id,
            cells: [
              name,
              lengthText(minutesOfState(own, true)),
              lengthText(minutesOfState(own, false)),
            ],
          };
        })}
      />
      <Row>
        <Button
          onPress={() => {
            saveText(fileOf(lines, texts), `${texts.fileName}-${from}-${until}.csv`);
          }}
        >
          {texts.download}
        </Button>
      </Row>
      <Note>{texts.payWhy}</Note>
    </Stack>
  );
}

const WEEKS = ['1', '2', '3', '4', '5'] as const;

function SetPeriod({ studioId, period }: { studioId: string; period: Period }) {
  const texts = useMessages().timePage;
  return (
    <OpenForm label={texts.setPeriod}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/time-cards/pay-period"
          needs={() => ['first_monday']}
          read={(typed) => ({
            studio_id: studioId,
            period: {
              first_monday: typed.text('first_monday'),
              weeks: typed.number('weeks'),
            },
          })}
          onDone={close}
          more={cancel}
        >
          <SelectField
            name="weeks"
            label={texts.weeks}
            value={String(period.weeks)}
            choices={WEEKS.map((one) => [one, texts.weekCount(Number(one))])}
          />
          <TextField
            name="first_monday"
            type="date"
            label={texts.firstMonday}
            hint={texts.firstMondayHint}
            value={period.first_monday}
          />
        </ActForm>
      )}
    </OpenForm>
  );
}
