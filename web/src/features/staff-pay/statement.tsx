import { Link } from '@tanstack/react-router';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { csvOf } from '../../domain/csv.ts';
import { dateText } from '../../domain/days.ts';
import { amountText } from '../../domain/money.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { LongTextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Button, Note, Onward, Row, Stack } from '../../ui/page.tsx';
import { MarkPaid, Release } from './acts.tsx';
import { AddExtra } from './extra.tsx';
import { useBasisText, useLineName } from './facts.ts';
import { Gaps } from './gaps.tsx';
import { Lines, Sums } from './lines.tsx';
import { State } from './period.tsx';
import type { Around } from './place.ts';

type Detail = Schemas['PayDetail'];

/** What one person is owed for one pay period, line by line. */
export function OneStatement({
  day,
  personId,
  statementId,
  ...around
}: Around & { day: string; personId: string; statementId: string | null }) {
  const { studioId } = around;
  const texts = useMessages().staffPayPage;
  const reading = useRead('/api/v1/pay/statement', {
    studio_id: studioId,
    person_id: personId,
    day,
    statement_id: statementId,
  });
  return (
    <>
      <Onward>
        <Link to="/staff-pay" search={{ studio: studioId, view: 'period', day }}>
          {texts.back}
        </Link>
      </Onward>
      <Shown reading={reading}>{(detail) => <Whole {...around} detail={detail} />}</Shown>
    </>
  );
}

function Whole({ detail, ...around }: Around & { detail: Detail }) {
  const texts = useMessages().staffPayPage;
  const language = useLanguage();
  const { sum, lines, currency, from, until } = detail;
  const mayChange = around.edits && sum.may_change;
  return (
    <>
      <h2>{sum.person}</h2>
      <p>
        {texts.span(dateText(from, language), dateText(until, language))} <State sum={sum} />
      </p>
      {sum.held_because != null && <Note>{texts.held(sum.held_because)}</Note>}
      {sum.gaps.length > 0 && (
        <Gaps gaps={sum.gaps} studioId={around.studioId} personId={sum.person_id} />
      )}
      {sum.late.length > 0 && (
        <>
          <Note>{texts.late}</Note>
          <Gaps gaps={sum.late} studioId={around.studioId} personId={sum.person_id} />
        </>
      )}
      <Lines
        lines={lines}
        currency={currency}
        extra={({ about, label, basis }) =>
          mayChange &&
          about.type === 'extra' &&
          basis.type === 'extra' && (
            <ActButton
              path="/api/v1/pay/extras/remove"
              input={{ studio_id: around.studioId, pay_extra_id: about.of }}
              said={texts.removeOne(label)}
            >
              {texts.remove}
            </ActButton>
          )
        }
      />
      <Stack>
        <Sums sum={sum} currency={currency} />
        <Row>
          {mayChange && <Next {...around} detail={detail} />}
          {mayChange && (
            <AddExtra
              studioId={around.studioId}
              personId={sum.person_id}
              currency={currency}
              day={until}
            />
          )}
          <Download detail={detail} />
        </Row>
        {around.edits && !sum.may_change && <Note>{texts.ownPay}</Note>}
        <Note>{texts.beforeTaxes}</Note>
      </Stack>
    </>
  );
}

/** What can be done with it now. */
function Next({ studioId, zone, detail: { sum, currency, from } }: Around & { detail: Detail }) {
  const texts = useMessages().staffPayPage;
  const { state, person_id, statement_id } = sum;
  const facts = { studioId, currency, people: [sum] };
  switch (state) {
    case 'ready':
      return (
        <>
          <Release {...facts} day={from} />
          <Hold studioId={studioId} personId={person_id} day={from} />
        </>
      );
    case 'open':
      return <Hold studioId={studioId} personId={person_id} day={from} />;
    case 'held':
      return (
        <ActButton
          path="/api/v1/pay/hold"
          input={{ studio_id: studioId, person_id, day: from, because: null }}
        >
          {texts.letGo}
        </ActButton>
      );
    case 'released':
      return <MarkPaid {...facts} zone={zone} />;
    case 'nothing':
      return null;
    case 'paid':
      return (
        <ActButton
          path="/api/v1/pay/mark-paid"
          input={{
            studio_id: studioId,
            statement_ids: statement_id == null ? [] : [statement_id],
            paid: null,
          }}
        >
          {texts.notPaid}
        </ActButton>
      );
  }
}

function Hold({ studioId, personId, day }: { studioId: string; personId: string; day: string }) {
  const texts = useMessages().staffPayPage;
  return (
    <OpenForm label={texts.hold}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/pay/hold"
          submit={texts.hold}
          needs={() => ['because']}
          read={(typed) => ({
            studio_id: studioId,
            person_id: personId,
            day,
            because: typed.text('because'),
          })}
          onDone={close}
          more={cancel}
        >
          <LongTextField name="because" label={texts.holdWhy} hint={texts.holdWhyHint} />
        </ActForm>
      )}
    </OpenForm>
  );
}

/** Every line as a file, for whoever runs the payroll. */
function Download({ detail: { sum, lines, currency, from, until } }: { detail: Detail }) {
  const texts = useMessages().staffPayPage;
  const { saveText } = usePlatform();
  const nameOf = useLineName();
  const basisOf = useBasisText(currency);
  return (
    <Button
      quiet
      onPress={() => {
        const rows = lines.map((line) => [
          sum.person,
          line.day,
          nameOf(line),
          basisOf(line),
          amountText(line.amount, currency),
        ]);
        const name = `${texts.fileName}-${sum.person.replaceAll(/\s+/g, '-')}-${from}-${until}`;
        saveText(csvOf([texts.lineHeads, ...rows]), `${name}.csv`);
      }}
    >
      {texts.downloadOne}
    </Button>
  );
}
