import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { SelectField, TextField } from '../../parts/form.tsx';
import { can, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { readSpan, SpanField, useSpanText } from '../../parts/span-field.tsx';
import { SubstituteRules } from './substitute-rules.tsx';
import { Item, List, Note, Row, Section } from '../../ui/page.tsx';

type Rules = Schemas['RuleSet'];

const LATE = ['keep_use', 'give_back'] as const satisfies readonly Rules['late_cancel'][];
const MISSED = [
  'keep_use',
  'give_back',
  'do_not_mark',
] as const satisfies readonly Rules['no_show'][];
const LINES = ['book_them', 'ask_them', 'off'] as const satisfies readonly Rules['waitlist'][];
const WITHOUT = [
  'refuse',
  'at_desk',
  'pay_online',
] as const satisfies readonly Rules['without_pass'][];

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
  return (
    <Section title={name}>
      <Shown reading={useRead('/api/v1/studios/booking-rules', { studio_id })}>
        {({ rules, version }) => (
          <>
            <Told rules={rules} />
            <Row>
              <OpenForm label={messages.settingsPage.change} title={`${texts.title} · ${name}`}>
                {(close, cancel) => (
                  <ActForm
                    path="/api/v1/studios/booking-rules/set"
                    version={version}
                    wholes={WHOLES}
                    read={(typed, opened) => ({
                      studio_id,
                      version: opened,
                      rules: readRules(typed, rules),
                    })}
                    onDone={close}
                    more={cancel}
                  >
                    <Note>{texts.countNow}</Note>
                    <WhenFields rules={rules} />
                    <WaitFields rules={rules} />
                  </ActForm>
                )}
              </OpenForm>
            </Row>
          </>
        )}
      </Shown>
      <SubstituteRules studioId={studio_id} name={name} />
    </Section>
  );
}

function Told({ rules }: { rules: Rules }) {
  const texts = useMessages().rulesPage;
  const spanText = useSpanText();
  const told = [
    [texts.opens, String(rules.opens_days)],
    [texts.cancel, spanText(rules.cancel_minutes)],
    [texts.lateCancel, rules.late_cancel === 'keep_use' ? texts.keepUse : texts.giveBack],
    [texts.waitlist, texts.waitlists[rules.waitlist]],
    [texts.withoutPass, texts.withoutPasses[rules.without_pass]],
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

const readRules = (typed: Typed, before: Rules): Rules => ({
  opens_days: typed.number('rules.opens_days'),
  closes_minutes: readSpan(typed, 'rules.closes_minutes'),
  cancel_minutes: readSpan(typed, 'rules.cancel_minutes'),
  late_cancel: LATE.find((one) => one === typed.text('rules.late_cancel')) ?? before.late_cancel,
  no_show: MISSED.find((one) => one === typed.text('rules.no_show')) ?? before.no_show,
  waitlist: LINES.find((one) => one === typed.text('rules.waitlist')) ?? before.waitlist,
  waitlist_most: typed.number('rules.waitlist_most'),
  offer_minutes: readSpan(typed, 'rules.offer_minutes'),
  quiet_minutes: readSpan(typed, 'rules.quiet_minutes'),
  extra_days: typed.number('rules.extra_days'),
  without_pass:
    WITHOUT.find((one) => one === typed.text('rules.without_pass')) ?? before.without_pass,
  remind_hours: typed.number('rules.remind_hours'),
});

function WhenFields({ rules }: { rules: Rules }) {
  const texts = useMessages().rulesPage;
  const used = { keep_use: texts.keepUse, give_back: texts.giveBack, do_not_mark: texts.doNotMark };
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
