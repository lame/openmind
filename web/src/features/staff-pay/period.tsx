import { Link } from '@tanstack/react-router';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { csvOf } from '../../domain/csv.ts';
import { dateText, later } from '../../domain/days.ts';
import { amountText } from '../../domain/money.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Badge, Button, Item, List, Note, Row, Section } from '../../ui/page.tsx';
import { MarkPaid, Release } from './acts.tsx';
import { AddForSomeone } from './extra.tsx';
import { useMoney } from './facts.ts';
import type { Around, Sum } from './place.ts';

type Pay = Schemas['PeriodPay'];

/** Everyone who is owed something for one pay period. */
export function Period({ day, ...around }: Around & { day: string | null }) {
  const texts = useMessages().staffPayPage;
  const reading = useRead('/api/v1/pay', { studio_id: around.studioId, day });
  const { outcome } = reading;
  if (outcome?.type === 'problem' && outcome.problem.code === 'not_found') {
    return (
      <p>
        {texts.noPeriod}{' '}
        <Link to="/hours" search={{ studio: around.studioId, view: 'pay' }}>
          {texts.setPeriod}
        </Link>
      </p>
    );
  }
  return <Shown reading={reading}>{(pay) => <OnePeriod {...around} pay={pay} />}</Shown>;
}

function OnePeriod({ pay, ...around }: Around & { pay: Pay }) {
  const texts = useMessages().staffPayPage;
  const language = useLanguage();
  const { from, until, items } = pay;
  return (
    <>
      <h2>{texts.span(dateText(from, language), dateText(until, language))}</h2>
      <Row>
        <Button
          quiet
          onPress={() => {
            around.go({ day: later(from, -1) });
          }}
        >
          {texts.earlier}
        </Button>
        <Button
          quiet
          onPress={() => {
            around.go({ day: later(until, 1) });
          }}
        >
          {texts.later}
        </Button>
      </Row>
      {items.length === 0 ? (
        <>
          <p>{texts.nobody}</p>
          <Note>{texts.nobodyWhy}</Note>
        </>
      ) : (
        <People {...around} pay={pay} />
      )}
      {around.edits && (
        <Row>
          <AddForSomeone studioId={around.studioId} day={until} />
        </Row>
      )}
      {pay.left_behind.length > 0 && <LeftBehind studioId={around.studioId} pay={pay} />}
      {pay.others.length > 0 && <Others {...around} pay={pay} />}
    </>
  );
}

/** The table as a file. Amounts have a point in every language, so that programs can read them. */
const fileOf = ({ items, from, until, currency }: Pay, texts: Messages['staffPayPage']): string =>
  csvOf([
    texts.fileHeads,
    ...items.map(({ person, state, total, to_pay, paid }) => [
      person,
      from,
      until,
      texts.states[state],
      amountText(total, currency),
      amountText(to_pay, currency),
      paid?.on ?? '',
      paid == null ? '' : texts.ways[paid.how],
    ]),
  ]);

function People({ pay, studioId, zone, edits }: Around & { pay: Pay }) {
  const texts = useMessages().staffPayPage;
  const { saveText } = usePlatform();
  const { items, from, until, currency } = pay;
  const mine = edits ? items.filter(({ may_change }) => may_change) : [];
  const ready = mine.filter(({ state }) => state === 'ready');
  const unpaid = mine.filter(({ state }) => state === 'released');
  const facts = { studioId, currency };
  return (
    <>
      <List>
        {items.map((sum) => (
          <OnePerson key={sum.person_id} sum={sum} studioId={studioId} pay={pay} />
        ))}
      </List>
      <Row>
        {ready.length > 0 && <Release {...facts} day={from} people={ready} />}
        {unpaid.length > 0 && <MarkPaid {...facts} zone={zone} people={unpaid} />}
        <Button
          quiet
          onPress={() => {
            saveText(fileOf(pay, texts), `${texts.fileName}-${from}-${until}.csv`);
          }}
        >
          {texts.download}
        </Button>
      </Row>
      <Note>{texts.beforeTaxes}</Note>
    </>
  );
}

const LOOKS = {
  open: { look: 'bad' },
  held: { look: 'bad' },
  ready: {},
  released: {},
  paid: { look: 'good' },
  nothing: {},
} as const;

export function State({ sum: { state } }: { sum: Sum }) {
  return <Badge {...LOOKS[state]}>{useMessages().staffPayPage.states[state]}</Badge>;
}

function OnePerson({ sum, studioId, pay }: { sum: Sum; studioId: string; pay: Pay }) {
  const texts = useMessages().staffPayPage;
  const money = useMoney(pay.currency);
  return (
    <Item actions={<strong>{money(sum.to_pay)}</strong>}>
      <Link
        to="/staff-pay"
        search={{ studio: studioId, view: 'period', day: pay.from, person: sum.person_id }}
      >
        {sum.person}
      </Link>{' '}
      <State sum={sum} />
      {sum.held_because != null && <Note>{texts.held(sum.held_because)}</Note>}
    </Item>
  );
}

/** What was never released, so that nobody is forgotten. */
function LeftBehind({ studioId, pay }: { studioId: string; pay: Pay }) {
  const texts = useMessages().staffPayPage;
  const language = useLanguage();
  return (
    <Section title={texts.leftBehind}>
      <Note>{texts.leftBehindWhy}</Note>
      <List>
        {pay.left_behind.map(({ person_id, person, from, until }) => (
          <Item key={`${person_id}:${from}`}>
            <Link
              to="/staff-pay"
              search={{ studio: studioId, view: 'period', day: from, person: person_id }}
            >
              {person}
            </Link>{' '}
            · {texts.span(dateText(from, language), dateText(until, language))}
          </Item>
        ))}
      </List>
    </Section>
  );
}

/** Released before, and still to be paid, or for days that this period has too. */
function Others({ studioId, zone, edits, pay: { others, currency } }: Around & { pay: Pay }) {
  const texts = useMessages().staffPayPage;
  const language = useLanguage();
  const money = useMoney(currency);
  return (
    <Section title={texts.others}>
      <Note>{texts.othersWhy}</Note>
      <List>
        {others.map((one) => (
          <Item
            key={one.statement_id}
            actions={
              <>
                {edits && one.may_change && one.paid == null && one.to_pay > 0 && (
                  <MarkPaid studioId={studioId} currency={currency} zone={zone} people={[one]} />
                )}
                <strong>{money(one.to_pay)}</strong>
              </>
            }
          >
            <Link
              to="/staff-pay"
              search={{
                studio: studioId,
                view: 'period',
                day: one.from,
                person: one.person_id,
                statement: one.statement_id,
              }}
            >
              {one.person}
            </Link>{' '}
            · {texts.span(dateText(one.from, language), dateText(one.until, language))}
            {one.paid != null && (
              <Note>
                {texts.paidThen(dateText(one.paid.on, language), texts.ways[one.paid.how])}
              </Note>
            )}
          </Item>
        ))}
      </List>
    </Section>
  );
}
