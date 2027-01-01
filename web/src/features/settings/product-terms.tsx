import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { type Cents, ZERO } from '../../domain/cents.ts';
import { dateText } from '../../domain/days.ts';
import { amountsOf } from '../../domain/gift.ts';
import { amountOf, amountText } from '../../domain/money.ts';
import type { Typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { useOffer } from '../../parts/company.ts';
import { SelectField, TextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Select } from '../../ui/field.tsx';
import { Note } from '../../ui/page.tsx';

export type Terms = Schemas['ProductInfo']['terms'];
export type Kind = Terms['type'];
type Of<K extends Kind> = Extract<Terms, { type: K }>;
type Lasts = Of<'pack'>['valid']['lasts'];

const STARTS = ['first_use', 'purchase'] as const;
const UNITS = ['days', 'months'] as const;
const INTERVALS = ['weeks', 'months', 'years'] as const;

/** Whether it lets someone into sessions, so it must say into which. */
export const lets = (kind: Kind): boolean =>
  kind === 'drop_in' || kind === 'pack' || kind === 'membership';

/** `undefined` for what stays empty. */
const count = (typed: Typed, name: string): number | undefined =>
  typed.text(name) === '' ? undefined : typed.number(name);

const readLasts = (typed: Typed): Lasts => {
  const many = count(typed, 'lasts');
  return many === undefined
    ? { type: 'forever' }
    : { type: UNITS.find((one) => one === typed.text('lasts.unit')) ?? 'days', count: many };
};

const readValid = (typed: Typed): Of<'pack'>['valid'] => ({
  starts: STARTS.find((one) => one === typed.text('starts')) ?? 'first_use',
  lasts: readLasts(typed),
});

function readMembership(typed: Typed, currency: string): Of<'membership'> {
  const uses = count(typed, 'uses');
  const freeze = count(typed, 'freeze');
  return {
    type: 'membership',
    every: {
      type: INTERVALS.find((one) => one === typed.text('every.unit')) ?? 'months',
      count: typed.number('every'),
    },
    uses: uses === undefined ? { type: 'unlimited' } : { type: 'count', count: uses },
    sign_up_fee: amountOf(typed.text('sign_up_fee'), currency) ?? ZERO,
    commitment: count(typed, 'commitment') ?? null,
    freeze: freeze === undefined ? { type: 'never' } : { type: 'days_in_a_year', count: freeze },
    // Without an end to the visits, none is left over.
    rollover: uses === undefined ? null : (count(typed, 'rollover') ?? null),
  };
}

function readGift(typed: Typed, currency: string): Of<'gift_card'> {
  const [least, most] = [typed.text('least'), typed.text('most')];
  return {
    type: 'gift_card',
    choices: amountsOf(typed.text('choices'), currency) ?? [],
    custom:
      least === '' && most === ''
        ? null
        : { least: amountOf(least, currency) ?? ZERO, most: amountOf(most, currency) ?? ZERO },
    lasts: readLasts(typed),
  };
}

/** What is wrong with the amounts of a gift card. */
function giftMisfits(typed: Typed, currency: string): string[] {
  const { choices, custom } = readGift(typed, currency);
  const isUnread = amountsOf(typed.text('choices'), currency) === null;
  const isNone = choices.length === 0 && custom == null;
  const fits = custom == null || (custom.least > 0 && custom.least <= custom.most);
  return [...(isUnread || isNone ? ['choices'] : []), ...(fits ? [] : ['least', 'most'])];
}

/** What can be made here. Rooms by the hour have no screen to buy them yet. */
export const KINDS = [
  'pack',
  'drop_in',
  'membership',
  'course',
  'gift_card',
  'retail',
  'fee',
] as const;
export type Made = (typeof KINDS)[number];

const READ: Readonly<Record<Made, (typed: Typed, currency: string) => Terms>> = {
  drop_in: (typed) => ({ type: 'drop_in', valid: readValid(typed) }),
  pack: (typed) => ({ type: 'pack', uses: typed.number('uses'), valid: readValid(typed) }),
  membership: readMembership,
  course: (typed) => ({ type: 'course', run: typed.text('run') }),
  gift_card: readGift,
  retail: () => ({ type: 'retail' }),
  fee: () => ({ type: 'fee' }),
};

export const readTerms = (typed: Typed, kind: Made, currency: string): Terms =>
  READ[kind](typed, currency);

/** The same for one that is there. Which course it is stays, and so do kinds that are not made here. */
export function changedTerms(typed: Typed, now: Terms, currency: string): Terms {
  const kind = KINDS.find((one) => one === now.type && one !== 'course');
  return kind === undefined ? now : readTerms(typed, kind, currency);
}

/** The fields that may not stay empty. */
export const NEEDED: Readonly<Partial<Record<Kind, readonly string[]>>> = {
  pack: ['uses'],
  membership: ['every'],
};

/** The most that the server reads in each. */
const MOST = {
  uses: 65_535,
  lasts: 36_500,
  every: 255,
  commitment: 255,
  freeze: 365,
  rollover: 65_535,
} as const;
const fits = (text: string, most: number): boolean =>
  text === '' || (/^\d{1,5}$/.test(text) && Number(text) >= 1 && Number(text) <= most);

/** The filled fields that hold no number from one on, or no amount. */
export function termsMisfits(typed: Typed, kind: Kind, currency: string): string[] {
  const inMonths = typed.text('lasts.unit') === 'months';
  const counts = Object.entries({ ...MOST, ...(inMonths && { lasts: 255 }) })
    .filter(([name, most]) => !fits(typed.text(name), most))
    .map(([name]) => name);
  const fee = typed.text('sign_up_fee');
  const isFee = fee === '' || amountOf(fee, currency) !== null;
  return [
    ...counts,
    ...(isFee ? [] : ['sign_up_fee']),
    ...(kind === 'gift_card' ? giftMisfits(typed, currency) : []),
  ];
}

export function TermsFields({
  kind,
  now,
  currency,
}: {
  kind: Kind;
  now?: Terms | undefined;
  currency: string;
}) {
  switch (kind) {
    case 'drop_in':
      return <ValidFields now={now} />;
    case 'pack':
      return <PackFields now={now} />;
    case 'membership':
      return <MembershipFields now={now} currency={currency} />;
    case 'course':
      return now === undefined ? <CourseField /> : null;
    case 'gift_card':
      return <GiftFields now={now} currency={currency} />;
    case 'retail':
    case 'fee':
    case 'rental':
      return null;
  }
}

function PackFields({ now }: { now: Terms | undefined }) {
  const texts = useMessages().productsPage;
  return (
    <>
      <TextField
        name="uses"
        type="number"
        label={texts.uses}
        value={now?.type === 'pack' ? now.uses : 10}
      />
      <ValidFields now={now} />
    </>
  );
}

const USUAL = { starts: 'first_use', lasts: { type: 'months', count: 6 } } as const;

function GiftFields({ now, currency }: { now: Terms | undefined; currency: string }) {
  const texts = useMessages().creditPage;
  const { choices, custom, lasts } =
    now?.type === 'gift_card'
      ? now
      : { choices: [], custom: null, lasts: { type: 'forever' } as const };
  const typed = (amount: Cents | undefined) =>
    amount === undefined ? '' : amountText(amount, currency);
  return (
    <>
      <TextField
        name="choices"
        label={texts.fixed(currency)}
        hint={texts.fixedHint}
        value={choices.map(typed).join(' ')}
      />
      <TextField
        name="least"
        label={texts.least(currency)}
        hint={texts.rangeHint}
        value={typed(custom?.least)}
      />
      <TextField name="most" label={texts.most(currency)} value={typed(custom?.most)} />
      <LastsFields lasts={lasts} />
    </>
  );
}

function ValidFields({ now }: { now: Terms | undefined }) {
  const texts = useMessages().productsPage;
  const { lasts, starts } = now !== undefined && 'valid' in now ? now.valid : USUAL;
  return (
    <>
      <LastsFields lasts={lasts} />
      <SelectField
        name="starts"
        label={texts.starts}
        value={starts}
        choices={STARTS.map((one) => [one, texts.startsOn[one]])}
      />
    </>
  );
}

function LastsFields({ lasts }: { lasts: Lasts }) {
  const texts = useMessages().productsPage;
  return (
    <>
      <TextField
        name="lasts"
        type="number"
        label={texts.lasts}
        hint={texts.lastsHint}
        value={lasts.type === 'forever' ? '' : lasts.count}
      />
      <SelectField
        name="lasts.unit"
        label={texts.lastsIn}
        value={lasts.type === 'forever' ? 'months' : lasts.type}
        choices={UNITS.map((one) => [one, texts.units[one]])}
      />
    </>
  );
}

const NEW: Of<'membership'> = {
  type: 'membership',
  every: { type: 'months', count: 1 },
  uses: { type: 'unlimited' },
  sign_up_fee: ZERO,
  commitment: null,
  freeze: { type: 'never' },
  rollover: null,
};

function MembershipFields({ now, currency }: { now: Terms | undefined; currency: string }) {
  const texts = useMessages().productsPage;
  const terms = now?.type === 'membership' ? now : NEW;
  const { every, uses, sign_up_fee, freeze } = terms;
  const more = [
    ['commitment', texts.commitment, terms.commitment ?? ''],
    ['freeze', texts.freeze, freeze.type === 'never' ? '' : freeze.count],
    ['rollover', texts.rollover, terms.rollover ?? ''],
  ] as const;
  return (
    <>
      <TextField name="every" type="number" label={texts.every} value={every.count} />
      <SelectField
        name="every.unit"
        label={texts.everyIn}
        value={every.type}
        choices={INTERVALS.map((one) => [one, texts.intervals[one]])}
      />
      <TextField
        name="uses"
        type="number"
        label={texts.usesEach}
        hint={texts.usesEachHint}
        value={uses.type === 'unlimited' ? '' : uses.count}
      />
      <TextField
        name="sign_up_fee"
        label={texts.signUpFee(currency)}
        hint={texts.noneHint}
        value={sign_up_fee === 0 ? '' : amountText(sign_up_fee, currency)}
      />
      {more.map(([name, label, value]) => (
        <TextField
          key={name}
          name={name}
          type="number"
          label={label}
          hint={texts.noneHint}
          value={value}
        />
      ))}
    </>
  );
}

/** One of the courses that are planned. Which one it is stays for good. */
function CourseField() {
  const texts = useMessages().productsPage;
  const [studio, setStudio] = useState<string>();
  return (
    <Shown reading={useRead('/api/v1/places')}>
      {({ items }) => {
        const studios = items
          .filter(({ state }) => state !== 'closed')
          .map((one) => [one.studio.studio_id, one.studio.name] as const);
        const here = studio ?? studios[0]?.[0];
        return (
          <>
            {studios.length > 1 && (
              <Select
                name="studio"
                label={texts.where}
                value={here}
                choices={studios}
                onPick={setStudio}
              />
            )}
            {here !== undefined && <CoursesAt key={here} studio={here} />}
          </>
        );
      }}
    </Shown>
  );
}

function CoursesAt({ studio }: { studio: string }) {
  const texts = useMessages().productsPage;
  const language = useLanguage();
  const { nameOf } = useOffer();
  return (
    <Shown reading={useRead('/api/v1/courses/office', { studio_id: studio })}>
      {({ items }) => {
        const runs = items.filter(({ state }) => state === 'draft' || state === 'open');
        return runs.length === 0 ? (
          <Note>{texts.noCourse}</Note>
        ) : (
          <SelectField
            name="run"
            label={texts.course}
            choices={runs.map(({ course_run_id, service_id, sessions }) => [
              course_run_id,
              texts.courseFrom(
                nameOf(service_id),
                sessions[0] === undefined ? '…' : dateText(sessions[0].when.day, language),
              ),
            ])}
          />
        );
      }}
    </Shown>
  );
}
