import { Link } from '@tanstack/react-router';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { momentText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Item, List, Note, Section, Tabs } from '../../ui/page.tsx';
import { OneVariable } from './one-variable.tsx';
import { TestDeployments, TestKeySection } from './test-deployments.tsx';
import { inAddress, type Place } from './variable-place.ts';

type Variables = Schemas['Variables'];

/** The variables and secrets, for what is live, for all tests, or for one test deployment. */
export function VariableSettings({ place }: { place: Place }) {
  return (
    <Shown reading={useRead('/api/v1/variables')}>
      {(all) => (all.is_test ? <OnTest all={all} /> : <OnLive all={all} place={place} />)}
    </Shown>
  );
}

function OnLive({ all, place }: { all: Variables; place: Place }) {
  const texts = useMessages().variablesPage;
  return (
    <>
      <Note>{texts.why}</Note>
      <Places all={all} place={place} />
      <div>
        <Note>{texts.placesWhy[place.of]}</Note>
        <List>
          {all.items.map((info) => (
            <OneVariable key={info.name} info={info} place={place} />
          ))}
        </List>
        {place.of === 'deployment' && <Forget all={all} name={place.name} />}
      </div>
      {place.of === 'test' && (
        <>
          <TestDeployments deployments={all.deployments} items={all.items} />
          <TestKeySection madeAt={all.test_key_made_at ?? null} />
        </>
      )}
      <Section title={texts.elsewhere}>
        <Note>{texts.elsewhereWhy}</Note>
      </Section>
    </>
  );
}

function Places({ all, place }: { all: Variables; place: Place }) {
  const texts = useMessages().variablesPage;
  const own = all.deployments.filter(({ name }) =>
    all.items.some(({ values }) =>
      values.some((value) => value.place.of === 'deployment' && value.place.name === name),
    ),
  );
  // Those with values of their own, and the one that is open. All of them stand under the tests.
  const names = new Set(own.map(({ name }) => name));
  if (place.of === 'deployment') {
    names.add(place.name);
  }
  const places: Place[] = [
    { of: 'live' },
    { of: 'test' },
    ...[...names].map((name) => ({ of: 'deployment', name }) as const),
  ];
  return (
    <Tabs label={texts.forWhom}>
      {places.map((one) => (
        <Link
          key={inAddress(one).for ?? ''}
          to="/settings/variables"
          search={inAddress(one)}
          activeOptions={{ exact: true }}
        >
          {one.of === 'deployment' ? one.name : texts.places[one.of]}
        </Link>
      ))}
    </Tabs>
  );
}

function Forget({ all, name }: { all: Variables; name: string }) {
  const texts = useMessages().variablesPage;
  const language = useLanguage();
  const known = all.deployments.find((one) => one.name === name);
  if (known === undefined) {
    return null;
  }
  return (
    <>
      <Note>
        {known.seen_at == null ? texts.neverSeen : texts.seen(momentText(known.seen_at, language))}
      </Note>
      <OpenForm label={texts.forget}>
        {(close, cancel) => (
          <ActForm
            path="/api/v1/variables/deployments/forget"
            read={() => ({ name })}
            submit={texts.forget}
            onDone={close}
            more={cancel}
          >
            <p>{texts.forgetWhy}</p>
          </ActForm>
        )}
      </OpenForm>
    </>
  );
}

/** In a test deployment there is nothing to change, only to see what it got. */
function OnTest({ all }: { all: Variables }) {
  const texts = useMessages().variablesPage;
  return (
    <Section title={texts.thisIsTest}>
      <Note>{texts.thisIsTestWhy}</Note>
      <List>
        {all.items.map(({ name, given, is_secret }) => (
          <Item key={name}>
            {name}
            <Note>
              {given == null ? texts.from.nowhere : is_secret ? texts.isHidden : given.value}
            </Note>
          </Item>
        ))}
      </List>
    </Section>
  );
}
