import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { type Cents, ZERO } from '../../domain/cents.ts';
import { amountOf, amountText, moneyText } from '../../domain/money.ts';
import type { Typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { SelectField, TextField } from '../../parts/form.tsx';
import { can, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { AnyStep, Step } from '../../parts/steps.tsx';
import { readSpan, SpanField, useSpanText } from '../../parts/span-field.tsx';
import { DeskRules } from './desk-rules.tsx';
import { SubstituteRules } from './substitute-rules.tsx';
import { Item, List, Note, Row, Section } from '../../ui/page.tsx';

type Rules = Schemas['RuleSet'];

const LATE = ['keep_use', 'give_back', 'fee'] as const satisfies readonly Rules['late_cancel'][];
const MISSED = [
  'keep_use',
  'give_back',
  'do_not_mark',
  'fee',
] as const satisfies readonly Rules['no_show'][];
const PAYERS = ['no_limit', 'everyone'] as const satisfies readonly Rules['fee_for'][];
const LINES = ['book_them', 'ask_them', 'off'] as const satisfies readonly Rules['waitlist'][];
const WITHOUT = [
  'refuse',
  'at_desk',
  'pay_online',
] as const satisfies readonly Rules['without_pass'][];
const UNPAID = ['email_bill', 'list_bill'] as const satisfies readonly Rules['unpaid_class'][];

const WHOLES = [
  'rules.opens_days',
  'rules.closes_minutes',
  'rules.cancel_minutes',
  'rules.waitlist_most',
  'rules.offer_minutes',
  'rules.quiet_minutes',
  'rules.extra_days',
  'rules.remind_hours',
];

/** When clients can book and cancel, studio by studio. */
export function RulesSettings() {
  const me = useMe();
  return (
    <Shown reading={useRead('/api/v1/places')}>
      {({ items }) =>
        items
          .filter(
            ({ state, studio }) => state !== 'closed' && can(me, 'offer.edit', studio.studio_id),
          )
          .map(({ studio }) => <RulesOf key={studio.studio_id} studio={studio} />)
      }
    </Shown>
  );
}

function RulesOf({ studio: { studio_id, name } }: { studio: Schemas['StudioInfo'] }) {
  const messages = useMessages();
  const texts = messages.rulesPage;
  const me = useMe();
  const reading = useRead('/api/v1/studios/booking-rules', { studio_id });
  return (
    <Section title={name}>
      <Shown reading={reading}>
        {({ rules, version, currency }) => (
          <>
            <Told rules={rules} currency={currency} />
            <Row>
              <OpenForm label={messages.settingsPage.change} title={`${texts.title} · ${name}`}>
                {(close, cancel) => (
                  <AnyStep titles={texts.steps}>
                    {(steps) => (
                      <ActForm
                        path="/api/v1/studios/booking-rules/set"
                        version={version}
                        steps={steps}
                        wholes={WHOLES}
                        read={(typed, opened) => ({
                          studio_id,
                          version: opened,
                          rules: readRules(typed, rules, currency),
                        })}
                        onDone={close}
                        more={cancel}
                      >
                        <Note>{texts.countNow}</Note>
                        <Step at={0}>
                          <WhenFields rules={rules} />
                        </Step>
                        <Step at={1}>
                          <FeeFields rules={rules} currency={currency} />
                        </Step>
                        <Step at={2}>
                          <WaitFields rules={rules} />
                        </Step>
                      </ActForm>
                    )}
                  </AnyStep>
                )}
              </OpenForm>
            </Row>
          </>
        )}
      </Shown>
      <SubstituteRules studioId={studio_id} name={name} />
      {can(me, 'passes.adjust', studio_id) && <DeskRules studioId={studio_id} name={name} />}
    </Section>
  );
}

function Told({ rules, currency }: { rules: Rules; currency: string }) {
  const texts = useMessages().rulesPage;
  const language = useLanguage();
  const lost = (rule: Rules['no_show'], fee: Cents) =>
    rule === 'fee' ? texts.feeOf(moneyText(fee, currency, language)) : usedTexts(texts)[rule];
  const spanText = useSpanText();
  const told = [
    [texts.opens, String(rules.opens_days)],
    [texts.cancel, spanText(rules.cancel_minutes)],
    [texts.lateCancel, lost(rules.late_cancel, rules.late_fee)],
    [texts.noShow, lost(rules.no_show, rules.no_show_fee)],
    ...(hasFee(rules) ? [[texts.feeFor, texts.feesFor[rules.fee_for]] as const] : []),
    [texts.waitlist, texts.waitlists[rules.waitlist]],
    [texts.withoutPass, texts.withoutPasses[rules.without_pass]],
    [texts.unpaidClass, texts.unpaidClasses[rules.unpaid_class]],
    [texts.remind, String(rules.remind_hours)],
  ] as const;
  return (
    <List>
      {told.map(([about, rule]) => (
        <Item key={about}>
          {rule}
          <Note>{about}</Note>
        </Item>
      ))}
    </List>
  );
}

const hasFee = ({ late_cancel, no_show }: Rules): boolean =>
  late_cancel === 'fee' || no_show === 'fee';

const usedTexts = (texts: Messages['rulesPage']) => ({
  keep_use: texts.keepUse,
  give_back: texts.giveBack,
  do_not_mark: texts.doNotMark,
  fee: texts.fee,
});

const readRules = (typed: Typed, before: Rules, currency: string): Rules => ({
  opens_days: typed.number('rules.opens_days'),
  closes_minutes: readSpan(typed, 'rules.closes_minutes'),
  cancel_minutes: readSpan(typed, 'rules.cancel_minutes'),
  late_cancel: LATE.find((one) => one === typed.text('rules.late_cancel')) ?? before.late_cancel,
  no_show: MISSED.find((one) => one === typed.text('rules.no_show')) ?? before.no_show,
  late_fee: amountOf(typed.text('rules.late_fee'), currency) ?? ZERO,
  no_show_fee: amountOf(typed.text('rules.no_show_fee'), currency) ?? ZERO,
  fee_for: PAYERS.find((one) => one === typed.text('rules.fee_for')) ?? before.fee_for,
  waitlist: LINES.find((one) => one === typed.text('rules.waitlist')) ?? before.waitlist,
  waitlist_most: typed.number('rules.waitlist_most'),
  offer_minutes: readSpan(typed, 'rules.offer_minutes'),
  quiet_minutes: readSpan(typed, 'rules.quiet_minutes'),
  extra_days: typed.number('rules.extra_days'),
  without_pass:
    WITHOUT.find((one) => one === typed.text('rules.without_pass')) ?? before.without_pass,
  unpaid_class:
    UNPAID.find((one) => one === typed.text('rules.unpaid_class')) ?? before.unpaid_class,
  remind_hours: typed.number('rules.remind_hours'),
  // It has a page of its own.
  own_check_in: before.own_check_in,
});

function WhenFields({ rules }: { rules: Rules }) {
  const texts = useMessages().rulesPage;
  const used = usedTexts(texts);
  return (
    <>
      <TextField
        name="rules.opens_days"
        type="number"
        label={texts.opens}
        value={rules.opens_days}
      />
      <SpanField name="rules.closes_minutes" label={texts.closes} minutes={rules.closes_minutes} />
      <SelectField
        name="rules.without_pass"
        label={texts.withoutPass}
        hint={texts.withoutPassHint}
        value={rules.without_pass}
        choices={WITHOUT.map((one) => [one, texts.withoutPasses[one]])}
      />
      <SelectField
        name="rules.unpaid_class"
        label={texts.unpaidClass}
        hint={texts.unpaidClassHint}
        value={rules.unpaid_class}
        choices={UNPAID.map((one) => [one, texts.unpaidClasses[one]])}
      />
      <SpanField name="rules.cancel_minutes" label={texts.cancel} minutes={rules.cancel_minutes} />
      <SelectField
        name="rules.late_cancel"
        label={texts.lateCancel}
        value={rules.late_cancel}
        choices={LATE.map((one) => [one, used[one]])}
      />
      <SelectField
        name="rules.no_show"
        label={texts.noShow}
        value={rules.no_show}
        choices={MISSED.map((one) => [one, used[one]])}
      />
      <TextField
        name="rules.remind_hours"
        type="number"
        label={texts.remind}
        hint={texts.remindHint}
        value={rules.remind_hours}
      />
    </>
  );
}

function FeeFields({ rules, currency }: { rules: Rules; currency: string }) {
  const texts = useMessages().rulesPage;
  const typed = (fee: Cents) => (fee === 0 ? '' : amountText(fee, currency));
  return (
    <>
      <TextField
        name="rules.late_fee"
        label={`${texts.lateFee} (${currency})`}
        hint={texts.feeHint}
        value={typed(rules.late_fee)}
      />
      <TextField
        name="rules.no_show_fee"
        label={`${texts.missedFee} (${currency})`}
        hint={texts.feeHint}
        value={typed(rules.no_show_fee)}
      />
      <SelectField
        name="rules.fee_for"
        label={texts.feeFor}
        value={rules.fee_for}
        choices={PAYERS.map((one) => [one, texts.feesFor[one]])}
      />
    </>
  );
}

function WaitFields({ rules }: { rules: Rules }) {
  const texts = useMessages().rulesPage;
  return (
    <>
      <SelectField
        name="rules.waitlist"
        label={texts.waitlist}
        value={rules.waitlist}
        choices={LINES.map((one) => [one, texts.waitlists[one]])}
      />
      <TextField
        name="rules.waitlist_most"
        type="number"
        label={texts.waitlistMost}
        value={rules.waitlist_most}
      />
      <SpanField name="rules.offer_minutes" label={texts.offer} minutes={rules.offer_minutes} />
      <SpanField name="rules.quiet_minutes" label={texts.quiet} minutes={rules.quiet_minutes} />
      <TextField
        name="rules.extra_days"
        type="number"
        label={texts.extraDays}
        value={rules.extra_days}
      />
    </>
  );
}
