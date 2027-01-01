import { Link, useNavigate } from '@tanstack/react-router';
import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { momentText } from '../../domain/days.ts';
import type { Typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { Form, TextField } from '../../parts/form.tsx';
import { found } from '../../parts/use-rules.ts';
import { Button, Code, Item, List, Note, Row, Section } from '../../ui/page.tsx';
import { type Info, inAddress, isName } from './variable-place.ts';

/** Every test deployment that is known, and a way to one that did not ask yet. */
export function TestDeployments({
  deployments,
  items,
}: {
  deployments: readonly Schemas['DeploymentInfo'][];
  items: readonly Info[];
}) {
  const texts = useMessages().variablesPage;
  const language = useLanguage();
  const countOf = (name: string): number =>
    items
      .flatMap(({ values }) => values)
      .filter(({ place }) => place.of === 'deployment' && place.name === name).length;
  return (
    <Section title={texts.deployments}>
      <Note>{texts.deploymentsWhy}</Note>
      {deployments.length === 0 && <p>{texts.noDeployments}</p>}
      <List>
        {deployments.map(({ name, seen_at }) => (
          <Item key={name}>
            <Link to="/settings/variables" search={inAddress({ of: 'deployment', name })}>
              {name}
            </Link>
            <Note>
              {seen_at == null ? texts.neverSeen : texts.seen(momentText(seen_at, language))}
              {' · '}
              {texts.ownValues(countOf(name))}
            </Note>
          </Item>
        ))}
      </List>
      <OpenForm label={texts.another}>
        {(close, cancel) => <AnotherForm onDone={close} cancel={cancel} />}
      </OpenForm>
    </Section>
  );
}

/** Nothing is sent. It leads to the page of that name, where the first value is set. */
function AnotherForm({ onDone, cancel }: { onDone: () => void; cancel: ReactNode }) {
  const texts = useMessages().variablesPage;
  const navigate = useNavigate();
  const nameIn = (typed: Typed) => typed.text('name').toLowerCase();
  return (
    <Form
      acting={{ busy: false, failure: undefined }}
      needs={() => ['name']}
      check={(typed) => (isName(nameIn(typed)) ? [] : [found('name', 'wrong_form')])}
      submit={texts.goOn}
      more={cancel}
      onSend={(typed) => {
        const name = nameIn(typed);
        onDone();
        void navigate({ to: '/settings/variables', search: inAddress({ of: 'deployment', name }) });
      }}
    >
      <TextField name="name" label={texts.deploymentName} hint={texts.deploymentNameHint} />
    </Form>
  );
}

/** The key with which test deployments ask the live one for their values. */
export function TestKeySection({ madeAt }: { madeAt: string | null }) {
  const texts = useMessages().variablesPage;
  const language = useLanguage();
  return (
    <Section title={texts.testKey}>
      <Note>{texts.testKeyWhy}</Note>
      <p>{madeAt === null ? texts.noKey : texts.keyMade(momentText(madeAt, language))}</p>
      <Row>
        <OpenForm label={madeAt === null ? texts.makeKey : texts.newKey}>
          {(close, cancel) => <KeyForm isAgain={madeAt !== null} onDone={close} cancel={cancel} />}
        </OpenForm>
        {madeAt !== null && (
          <OpenForm label={texts.takeKeyBack}>
            {(close, cancel) => (
              <ActForm
                path="/api/v1/variables/test-key/remove"
                read={() => ({})}
                submit={texts.takeKeyBack}
                onDone={close}
                more={cancel}
              >
                <p>{texts.takeKeyBackWhy}</p>
              </ActForm>
            )}
          </OpenForm>
        )}
      </Row>
    </Section>
  );
}

const PUT = 'npx wrangler preview base-config secret put TEST_KEY';
const PUT_IN_ONE = 'npx wrangler preview secret put TEST_KEY --name pr-12';

function KeyForm({
  isAgain,
  onDone,
  cancel,
}: {
  isAgain: boolean;
  onDone: () => void;
  cancel: ReactNode;
}) {
  const messages = useMessages();
  const texts = messages.variablesPage;
  const [key, setKey] = useState<string>();
  if (key !== undefined) {
    return (
      <>
        <p>{texts.copyNow}</p>
        <p>
          <Code>{key}</Code>
        </p>
        <p>{texts.putIt}</p>
        <p>
          <Code>{PUT}</Code>
        </p>
        <p>{texts.putInOne}</p>
        <p>
          <Code>{PUT_IN_ONE}</Code>
        </p>
        <Button onPress={onDone}>{messages.done}</Button>
      </>
    );
  }
  return (
    <ActForm
      path="/api/v1/variables/test-key/make"
      submit={texts.makeKey}
      read={() => ({})}
      onDone={(made) => {
        setKey(made.key);
      }}
      more={cancel}
    >
      <p>{isAgain ? texts.newKeyWhy : texts.makeKeyWhy}</p>
    </ActForm>
  );
}
