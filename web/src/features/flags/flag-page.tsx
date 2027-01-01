import { Link } from '@tanstack/react-router';
import { type ReactNode, useState } from 'react';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { SelectField } from '../../parts/form.tsx';
import { can, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { Tick } from '../../ui/field.tsx';
import { Badge, Note, Onward, Row, Section, Stack } from '../../ui/page.tsx';
import { AboutFields, purposeOf, tagsOf, VariationFields } from './flag-fields.tsx';
import { FlagTests } from './flag-tests.tsx';
import { History } from './history.tsx';
import { Plans } from './plans.tsx';
import { SettingPart } from './setting.tsx';
import { Triggers } from './triggers.tsx';
import { Usage } from './usage.tsx';
import { type Environment, type Flag, misfitsIn, readVariations, valueText } from './values.ts';

const ENVIRONMENTS = ['live', 'test'] as const satisfies readonly Environment[];
const STATES = ['active', 'deprecated', 'archived'] as const satisfies readonly Flag['state'][];

/** Everything about one flag. */
export function FlagPage({ flagKey }: { flagKey: string }) {
  const texts = useMessages().flagsPage;
  return (
    <>
      <Onward>
        <Link to="/marketing/flags">{texts.all}</Link>
      </Onward>
      <Shown reading={useRead('/api/v1/flags')}>
        {({ items }) => {
          const flag = items.find(({ key }) => key === flagKey);
          return flag === undefined ? <p>{texts.gone}</p> : <OneFlag flag={flag} />;
        }}
      </Shown>
    </>
  );
}

function OneFlag({ flag }: { flag: Flag }) {
  const texts = useMessages().flagsPage;
  const { words } = texts.proposed;
  const [environment, setEnvironment] = useState<Environment>('live');
  const place = { flag, environment };
  return (
    <>
      <Section title={flag.name}>
        <Stack>
          <About flag={flag} />
          <SelectField
            name="environment"
            label={texts.where}
            value={environment}
            choices={ENVIRONMENTS.map((one) => [one, words.environment[one]])}
            onPick={(value) => {
              setEnvironment(value === 'test' ? 'test' : 'live');
            }}
          />
        </Stack>
      </Section>
      <Section title={words.environment[environment]}>
        <SettingPart key={environment} place={place} />
      </Section>
      <Plans place={place} />
      <FlagTests place={place} />
      <Usage place={place} />
      <Triggers place={place} />
      <History place={place} />
    </>
  );
}

function About({ flag }: { flag: Flag }) {
  const texts = useMessages().flagsPage;
  const { words } = texts.proposed;
  const me = useMe();
  const { key, state, purpose, description, tags, for_sites, variations } = flag;
  return (
    <div>
      <Note>
        {[
          key,
          words.purpose[purpose],
          for_sites ? texts.forSites : texts.notForSites,
          ...tags,
        ].join(' · ')}
      </Note>
      {state !== 'active' && <Badge>{words.state[state]}</Badge>}
      {description !== '' && <p>{description}</p>}
      <p>
        {variations
          .map((one) => `${one.name || one.key}: ${valueText(one.value).slice(0, 100)}`)
          .join(' · ')}
      </p>
      {flag.can_go && <Note>{texts.canGo}</Note>}
      <Row>
        {can(me, 'marketing.edit') && (
          <OpenForm label={texts.change} said={`${texts.change}: ${flag.name}`}>
            {(close, cancel) => <ChangeFlag flag={flag} close={close} cancel={cancel} />}
          </OpenForm>
        )}
        {can(me, 'marketing.approve') && (
          <OpenForm label={texts.whereUsed}>
            {(close, cancel) => <StateForm flag={flag} close={close} cancel={cancel} />}
          </OpenForm>
        )}
      </Row>
    </div>
  );
}

interface Changing {
  readonly flag: Flag;
  readonly close: () => void;
  readonly cancel: ReactNode;
}

function ChangeFlag({ flag, close, cancel }: Changing) {
  const texts = useMessages().flagsPage;
  const mayEnd = can(useMe(), 'company.edit');
  return (
    <ActForm
      path="/api/v1/flags/change"
      version={flag.version}
      misfits={(typed) => misfitsIn(typed, flag.value_kind)}
      read={(typed, version) => ({
        key: flag.key,
        name: typed.text('name'),
        description: typed.text('description'),
        purpose: purposeOf(typed),
        variations: readVariations(typed, flag.value_kind, flag.variations),
        tags: tagsOf(typed),
        keeper_id: flag.keeper_id ?? null,
        two_people: flag.two_people && !mayEnd ? null : typed.isOn('two_people'),
        version,
      })}
      onDone={close}
      more={cancel}
    >
      <AboutFields flag={flag} />
      <VariationFields flag={flag} kind={flag.value_kind} />
      {flag.two_people && !mayEnd ? (
        <Note>{texts.twoPeople}</Note>
      ) : (
        <Tick name="two_people" label={texts.proposed.fields.two_people} on={flag.two_people} />
      )}
    </ActForm>
  );
}

function StateForm({ flag, close, cancel }: Changing) {
  const texts = useMessages().flagsPage;
  const { fields, words } = texts.proposed;
  return (
    <ActForm
      path="/api/v1/flags/state"
      version={flag.version}
      read={(typed, version) => ({
        key: flag.key,
        state: STATES.find((one) => one === typed.text('state')) ?? flag.state,
        for_sites: typed.isOn('for_sites'),
        version,
      })}
      onDone={close}
      more={cancel}
    >
      <SelectField
        name="state"
        label={fields.state}
        value={flag.state}
        choices={STATES.map((one) => [one, words.state[one]])}
      />
      <Tick name="for_sites" label={fields.for_sites} on={flag.for_sites} />
      <Note>{texts.forSitesMeans}</Note>
      <Note>{texts.endsTests}</Note>
    </ActForm>
  );
}
