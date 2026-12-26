import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { dateText, later, momentOn, onClock } from '../../domain/days.ts';
import { isCode, offOf } from '../../domain/discount.ts';
import { amountText, moneyText } from '../../domain/money.ts';
import type { Typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { SelectField, TextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Item, List, Note, Section } from '../../ui/page.tsx';

type Code = Schemas['DiscountInfo'];
type Plan = Code['plan'];
type Seller = Schemas['Seller'];

/** Days here are those of the seller, wherever the reader is. */
const startOf = (zone: string, day: string): string => momentOn(zone, { day, time: '00:00' });
const dayOf = (zone: string, moment: string, before = 0): string =>
  onClock(zone, new Date(new Date(moment).getTime() - before)).day;

/** The last day. The end is the first moment without it. */
const lastDay = (zone: string, { until }: Plan): string =>
  until == null ? '' : dayOf(zone, until, 1);

export function DiscountCodes({ sellers }: { sellers: readonly Seller[] }) {
  const texts = useMessages().discountsPage;
  const [first] = sellers;
  return (
    <Section title={texts.title}>
      <Note>{texts.why}</Note>
      <Shown reading={useRead('/api/v1/discounts')}>
        {({ items }) => (
          <>
            {items.length === 0 && <Note>{texts.none}</Note>}
            <List>
              {items.map((code) => (
                <OneCode
                  key={code.discount_id}
                  code={code}
                  zone={
                    sellers.find(({ merchant_id }) => merchant_id === code.merchant_id)
                      ?.time_zone ?? 'UTC'
                  }
                />
              ))}
            </List>
          </>
        )}
      </Shown>
      {first !== undefined && (
        <OpenForm label={texts.add}>
          {(close, cancel) => (
            <NewCode sellers={sellers} first={first} onDone={close} cancel={cancel} />
          )}
        </OpenForm>
      )}
    </Section>
  );
}

function useOffText(): (off: Plan['off'], currency: string) => string {
  const texts = useMessages().discountsPage;
  const language = useLanguage();
  return (off, currency) =>
    texts.offText(
      off.type === 'percent' ? `${off.bps / 100}%` : moneyText(off.amount, currency, language),
    );
}

/** How often it was used, and when it works. */
function useFacts(zone: string): (code: Code, now: Date) => string {
  const messages = useMessages();
  const [texts, days] = [messages.discountsPage, messages.productsPage];
  const language = useLanguage();
  return ({ plan, used }, now) => {
    const { from, until, most_uses, most_each } = plan;
    return [
      isOver(plan, now) ? texts.over : '',
      texts.used(used, most_uses ?? null),
      most_each == null ? '' : texts.each(most_each),
      from != null && isPlanned(plan, now) && !isOver(plan, now)
        ? days.fromDay(dateText(dayOf(zone, from), language))
        : '',
      until == null || isOver(plan, now)
        ? ''
        : days.untilDay(dateText(lastDay(zone, plan), language)),
    ]
      .filter((fact) => fact !== '')
      .join(' · ');
  };
}

/** Also one that was called off before it began. */
const isOver = ({ from, until }: Plan, now: Date): boolean =>
  until != null && (new Date(until) <= now || (from != null && new Date(until) <= new Date(from)));
const isPlanned = ({ from }: Plan, now: Date): boolean => from != null && new Date(from) > now;

/** Now, or its beginning if that is still to come. */
const endOf = (plan: Plan, now: Date): string =>
  plan.from != null && isPlanned(plan, now) ? plan.from : now.toISOString();

function OneCode({ code, zone }: { code: Code; zone: string }) {
  const messages = useMessages();
  const texts = messages.discountsPage;
  const offText = useOffText();
  const factsOf = useFacts(zone);
  const now = usePlatform().now();
  const { discount_id, version, plan, currency } = code;
  return (
    <Item
      actions={
        <>
          <OpenForm label={messages.settingsPage.change} said={texts.change(plan.code)}>
            {(close, cancel) => (
              <ChangeCode code={code} zone={zone} onDone={close} cancel={cancel} />
            )}
          </OpenForm>
          {!isOver(plan, now) && (
            <ActButton
              path="/api/v1/discounts/change"
              input={{ discount_id, version, plan: { ...plan, until: endOf(plan, now) } }}
              said={texts.endThis(plan.code)}
            >
              {texts.end}
            </ActButton>
          )}
        </>
      }
    >
      <strong>{plan.code}</strong> · {offText(plan.off, currency)}
      <Note>{factsOf(code, now)}</Note>
    </Item>
  );
}

const limitOf = (typed: Typed, name: string): number | null =>
  typed.text(name) === '' ? null : Number(typed.text(name));

/** What is typed, for a seller and what the code was before. */
function readPlan(typed: Typed, currency: string, zone: string, was?: Plan): Plan {
  const [from, until] = [typed.maybe('from'), typed.maybe('until')];
  // A day that nobody touched stays the moment that it was. So a code that was ended stays so.
  const isSame = was?.from != null && from === dayOf(zone, was.from);
  const isSameEnd = was?.until != null && until === lastDay(zone, was);
  return {
    code: typed.text('code'),
    off: offOf(typed.text('off'), currency) ?? { type: 'percent', bps: 0 },
    from: isSame ? was.from : from === null ? null : startOf(zone, from),
    until: isSameEnd ? was.until : until === null ? null : startOf(zone, later(until, 1)),
    most_uses: limitOf(typed, 'most_uses'),
    most_each: limitOf(typed, 'most_each'),
  };
}

const misfitsIn = (typed: Typed, currency: string): string[] => [
  ...(isCode(typed.text('code')) ? [] : ['code']),
  ...(offOf(typed.text('off'), currency) === null ? ['off'] : []),
  ...['most_uses', 'most_each'].filter((name) => !/^([1-9]\d{0,8})?$/.test(typed.text(name))),
];

interface Asked {
  readonly onDone: () => void;
  readonly cancel: ReactNode;
}

function NewCode({
  sellers,
  first,
  onDone,
  cancel,
}: Asked & { sellers: readonly Seller[]; first: Seller }) {
  const texts = useMessages().productsPage;
  const [picked, setPicked] = useState(first.merchant_id);
  const seller = sellers.find(({ merchant_id }) => merchant_id === picked) ?? first;
  return (
    <ActForm
      path="/api/v1/discounts/create"
      needs={() => ['code', 'off']}
      misfits={(typed) => misfitsIn(typed, seller.currency)}
      read={(typed) => ({
        merchant_id: seller.merchant_id,
        plan: readPlan(typed, seller.currency, seller.time_zone),
      })}
      onDone={onDone}
      more={cancel}
    >
      {sellers.length > 1 && (
        <SelectField
          name="merchant_id"
          label={texts.seller}
          choices={sellers.map(({ merchant_id, name }) => [merchant_id, name])}
          onPick={setPicked}
        />
      )}
      <PlanFields currency={seller.currency} />
    </ActForm>
  );
}

function ChangeCode({ code, zone, onDone, cancel }: Asked & { code: Code; zone: string }) {
  const { discount_id, version, plan, currency } = code;
  return (
    <ActForm
      path="/api/v1/discounts/change"
      version={version}
      needs={() => ['code', 'off']}
      misfits={(typed) => misfitsIn(typed, currency)}
      read={(typed, opened) => ({
        discount_id,
        version: opened,
        plan: readPlan(typed, currency, zone, plan),
      })}
      onDone={onDone}
      more={cancel}
    >
      <PlanFields currency={currency} now={plan} zone={zone} />
    </ActForm>
  );
}

/** What the fields hold when the form opens. */
function filled(currency: string, zone: string, now: Plan | undefined): Record<string, string> {
  if (now === undefined) {
    return {};
  }
  const { off, from, most_uses, most_each } = now;
  return {
    code: now.code,
    off: off.type === 'percent' ? `${off.bps / 100}%` : amountText(off.amount, currency),
    from: from == null ? '' : dayOf(zone, from),
    until: lastDay(zone, now),
    most_uses: String(most_uses ?? ''),
    most_each: String(most_each ?? ''),
  };
}

function PlanFields({
  currency,
  now,
  zone = 'UTC',
}: {
  currency: string;
  now?: Plan;
  zone?: string;
}) {
  const messages = useMessages();
  const [texts, days] = [messages.discountsPage, messages.productsPage];
  const values = filled(currency, zone, now);
  const field = (name: string) => ({ name, value: values[name] });
  return (
    <>
      <TextField {...field('code')} label={texts.code} hint={texts.codeHint} />
      <TextField
        {...field('off')}
        label={texts.off(currency)}
        hint={texts.offHint(amountText(500, currency))}
      />
      <TextField {...field('from')} type="date" label={days.from} hint={texts.fromHint} />
      <TextField {...field('until')} type="date" label={days.until} hint={days.untilHint} />
      <TextField
        {...field('most_uses')}
        inputMode="numeric"
        label={texts.mostUses}
        hint={texts.mostHint}
      />
      <TextField
        {...field('most_each')}
        inputMode="numeric"
        label={texts.mostEach}
        hint={texts.mostHint}
      />
    </>
  );
}
