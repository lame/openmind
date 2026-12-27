import { useState } from 'react';
import { equalParts } from '../../domain/percent.ts';
import { useMessages } from '../../i18n/context.ts';
import { SelectField, TextField, useWrongIn } from '../../parts/form.tsx';
import { Input, Select } from '../../ui/field.tsx';
import { Alert, Note } from '../../ui/page.tsx';
import { Repeated } from './repeated.tsx';
import {
  type By,
  type Flag,
  type Gradual,
  inUnit,
  isOther,
  type Serve,
  UNIT_NAMES,
  USUAL,
} from './values.ts';
import { choicesOf } from './words.ts';

const MOST_STEPS = 20;
const KINDS = ['one', 'split', 'gradual'] as const satisfies readonly Serve['type'][];
const PLANS = ['usual', 'careful', 'quick'] as const satisfies readonly (keyof typeof USUAL)[];

const byOf = (serve: Serve | undefined): By | undefined =>
  serve === undefined || serve.type === 'one' ? undefined : serve.by;

/** What those get whom a rule fits, or everyone else. `readServe` reads it. */
export function ServeFields({ flag, serve }: { flag: Flag; serve?: Serve | undefined }) {
  const texts = useMessages().flagsPage;
  const [type, setType] = useState<string>(serve?.type ?? 'one');
  const wrong = [useWrongIn('rules.serve'), useWrongIn('otherwise')];
  const isWrong = wrong.some((one) => one !== undefined);
  return (
    <>
      <SelectField
        name="serve.type"
        label={texts.proposed.fields.serve}
        value={type}
        choices={KINDS.map((one) => [one, texts.proposed.kinds[one]])}
        onPick={setType}
      />
      {type === 'one' && <OneField flag={flag} serve={serve} />}
      {type === 'split' && <Shares flag={flag} serve={serve} />}
      {type === 'gradual' && <GradualFields flag={flag} serve={serve} />}
      {type !== 'one' && <ByFields by={byOf(serve)} />}
      {isWrong && <Alert>{texts.wrongServe}</Alert>}
    </>
  );
}

function OneField({ flag, serve }: { flag: Flag; serve: Serve | undefined }) {
  return (
    <SelectField
      name="serve.variation"
      label={useMessages().flagsPage.variation}
      value={serve?.type === 'one' ? serve.variation : undefined}
      choices={choicesOf(flag)}
    />
  );
}

function Shares({ flag, serve }: { flag: Flag; serve: Serve | undefined }) {
  const texts = useMessages().flagsPage;
  const parts = equalParts(flag.variations.length);
  const shares = serve?.type === 'split' ? serve.shares : undefined;
  return (
    <>
      <Note>{texts.sharesMean}</Note>
      {flag.variations.map(({ key, name }, place) => (
        <div key={key}>
          <input type="hidden" name="shares.variation" value={key} />
          <Input
            name="shares.share"
            type="number"
            label={texts.shareOf(name || key)}
            value={
              shares === undefined
                ? parts[place]
                : (shares.find(({ variation }) => variation === key)?.share_bps ?? 0) / 100
            }
          />
        </div>
      ))}
    </>
  );
}

/** From what and to what a change goes that is edited, or that is new. */
function endsOf(flag: Flag, serve: Serve | undefined): readonly [string, string | undefined] {
  if (serve?.type === 'gradual') {
    return [serve.from, serve.to];
  }
  // What is there today is what everyone has now, if they all have the same.
  const from = serve?.type === 'one' && flag.live.setting.is_on ? serve.variation : undefined;
  const today = from ?? flag.live.setting.off;
  return [today, flag.variations.find(({ key }) => key !== today)?.key];
}

function GradualFields({ flag, serve }: { flag: Flag; serve: Serve | undefined }) {
  const texts = useMessages().flagsPage;
  const before: Gradual | undefined = serve?.type === 'gradual' ? serve : undefined;
  const [plan, setPlan] = useState<string>(before === undefined ? 'usual' : 'own');
  const usual = PLANS.find((one) => one === plan);
  const steps = usual === undefined ? (before?.steps ?? USUAL.usual) : USUAL[usual];
  const [from, to] = endsOf(flag, serve);
  return (
    <>
      <SelectField name="serve.from" label={texts.from} value={from} choices={choicesOf(flag)} />
      <SelectField name="serve.to" label={texts.to} value={to} choices={choicesOf(flag)} />
      <BeginsField before={before} />
      <SelectField
        name="plan"
        label={texts.howFast}
        value={plan}
        choices={[...PLANS.map((one) => [one, texts.plans[one]] as const), ['own', texts.ownSteps]]}
        onPick={setPlan}
      />
      {usual === undefined ? (
        <Repeated
          first={steps.length}
          least={1}
          most={MOST_STEPS}
          title={texts.step}
          add={texts.addStep}
        >
          {(which) => <StepFields step={steps[which]} />}
        </Repeated>
      ) : (
        steps.map((step) => <KnownStep key={step.share_bps} step={step} />)
      )}
      <Note>{texts.stepsMean}</Note>
    </>
  );
}

function BeginsField({ before }: { before: Gradual | undefined }) {
  const texts = useMessages().flagsPage;
  const now = ['now', texts.beginsNow] as const;
  return (
    <>
      <SelectField
        name="serve.begins"
        label={texts.begins}
        value={before === undefined ? 'now' : 'same'}
        choices={before === undefined ? [now] : [['same', texts.beginsAsBefore], now]}
      />
      {typeof before?.held_at === 'string' && <Note>{texts.staysHeld}</Note>}
    </>
  );
}

/** The name of the plan says it already. */
function KnownStep({ step }: { step: Gradual['steps'][number] }) {
  return (
    <>
      <input type="hidden" name="steps.share" value={step.share_bps / 100} />
      <input type="hidden" name="steps.long" value={step.minutes} />
      <input type="hidden" name="steps.unit" value="minutes" />
    </>
  );
}

function StepFields({ step }: { step: Gradual['steps'][number] | undefined }) {
  const texts = useMessages().flagsPage;
  const [long, unit] = inUnit(step?.minutes ?? 1_440);
  return (
    <>
      <Input
        name="steps.share"
        type="number"
        label={texts.stepShare}
        value={(step?.share_bps ?? 5_000) / 100}
      />
      <Input name="steps.long" type="number" label={texts.stepLong} value={long} />
      <Select
        name="steps.unit"
        label={texts.stepUnit}
        value={unit}
        choices={UNIT_NAMES.map((one) => [one, texts.units[one]])}
      />
    </>
  );
}

const kindOf = (by: By | undefined): string => {
  if (by === undefined) {
    return 'visitor';
  }
  return isOther(by) ? 'other' : by.kind;
};

/** Who keeps getting the same. `readBy` reads it. */
export function ByFields({ by, name = 'by' }: { by: By | undefined; name?: string }) {
  const texts = useMessages().flagsPage;
  const [kind, setKind] = useState(kindOf(by));
  return (
    <>
      <SelectField
        name={`${name}.kind`}
        label={texts.by}
        hint={texts.byHint}
        value={kind}
        choices={[
          ['visitor', texts.bys.visitor],
          ['person', texts.bys.person],
          ['other', texts.bys.other],
        ]}
        onPick={setKind}
      />
      {kind === 'other' && (
        <>
          <TextField name={`${name}.other`} label={texts.kind} value={by?.kind ?? 'visitor'} />
          <TextField
            name={`${name}.attribute`}
            label={texts.attribute}
            value={by?.attribute ?? undefined}
          />
        </>
      )}
    </>
  );
}
