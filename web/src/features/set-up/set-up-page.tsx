import type { Schemas } from '../../api/client.ts';
import { useAct } from '../../api/hooks.ts';
import { WITHOUT_CENTS } from '../../domain/money.ts';
import type { Typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ChoicesField, Form, SelectField, TextField } from '../../parts/form.tsx';
import { Step, StepByStep } from '../../parts/steps.tsx';
import { useRules } from '../../parts/use-rules.ts';
import { usePlatform } from '../../platform/platform.ts';
import { Note, Page } from '../../ui/page.tsx';

const CURRENCIES = Intl.supportedValuesOf('currency').filter((code) => !WITHOUT_CENTS.has(code));

const STYLES = ['both', 'classes', 'private'] as const;

const read = (typed: Typed): Schemas['SetUp'] => ({
  code: typed.text('code'),
  company_name: typed.text('company_name'),
  studio_name: typed.maybe('studio_name'),
  studio_style: STYLES.find((style) => style === typed.text('studio_style')) ?? 'both',
  owner: {
    given_name: typed.text('owner.given_name'),
    family_name: typed.text('owner.family_name'),
    email: typed.text('owner.email'),
  },
  language: typed.text('language'),
  time_zone: typed.text('time_zone'),
  currency: typed.text('currency'),
});

/** The first page of a new instance. It works once. */
export function SetUpPage({ onDone }: { onDone: () => void }) {
  const texts = useMessages().setUpPage;
  const acting = useAct('/api/v1/set-up');
  const send = async (input: Schemas['SetUp']) => {
    const outcome = await acting.act(input);
    if (outcome.type === 'ok') {
      onDone();
    }
  };
  const check = useRules('/api/v1/set-up', read);
  return (
    <Page title={texts.title}>
      <Note>{texts.intro}</Note>
      {/* Nobody can sign in yet, so there is nobody to keep it for. It is short for that reason. */}
      <StepByStep titles={texts.steps} onClose={onDone}>
        {(steps) => (
          <Form
            acting={acting}
            steps={steps}
            submit={texts.submit}
            check={check}
            onSend={(typed) => void send(read(typed))}
          >
            <Step at={0}>
              <BusinessFields />
            </Step>
            <Step at={1}>
              <OwnerFields />
            </Step>
            <Step at={2}>
              <PlaceFields />
            </Step>
          </Form>
        )}
      </StepByStep>
    </Page>
  );
}

function BusinessFields() {
  const texts = useMessages().setUpPage;
  return (
    <>
      <TextField name="code" required label={texts.code} hint={texts.codeHint} autoComplete="off" />
      <TextField name="company_name" required label={texts.company} autoComplete="organization" />
      <TextField name="studio_name" label={texts.studio} hint={texts.studioHint} />
      <ChoicesField
        name="studio_style"
        kind="one"
        label={texts.style}
        chosen={['both']}
        choices={STYLES.map((style) => [style, texts.styles[style]])}
      />
    </>
  );
}

function OwnerFields() {
  const names = useMessages().signInPage;
  return (
    <>
      <TextField
        name="owner.given_name"
        required
        label={names.givenName}
        autoComplete="given-name"
      />
      <TextField name="owner.family_name" label={names.familyName} autoComplete="family-name" />
      <TextField
        name="owner.email"
        required
        type="email"
        label={names.email}
        autoComplete="email"
      />
    </>
  );
}

function PlaceFields() {
  const texts = useMessages().setUpPage;
  const language = useLanguage();
  const { timeZone } = usePlatform();
  const currencies = new Intl.DisplayNames([language], { type: 'currency' });
  return (
    <>
      <SelectField
        name="language"
        label={texts.language}
        value={language}
        choices={[
          ['en', 'English'],
          ['es', 'Español'],
        ]}
      />
      <TextField
        name="time_zone"
        required
        label={texts.timeZone}
        value={timeZone}
        suggestions={Intl.supportedValuesOf('timeZone')}
      />
      <SelectField
        name="currency"
        label={texts.currency}
        value="USD"
        choices={CURRENCIES.map((code) => [code, `${code} · ${currencies.of(code) ?? code}`])}
      />
    </>
  );
}
