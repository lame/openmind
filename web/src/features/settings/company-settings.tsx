import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { LongTextField, SelectField, TextField } from '../../parts/form.tsx';
import { can, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { Button, Item, List, Note, Section } from '../../ui/page.tsx';
import { LANGUAGES } from './languages.ts';
import { OlderBrowsers } from './older-browsers.tsx';

/** What a business looks like that has chosen no colour. */
const USUAL_COLOR = '#2b5f5a';

/** A field for a colour always holds one, also when nobody chose it. */
const chosen = (color: string | null, before: string | null | undefined): string | null =>
  before == null && color === USUAL_COLOR ? null : color;

export function CompanySettings() {
  const texts = useMessages().settingsPage;
  const me = useMe();
  return (
    <>
      <Section title={texts.company}>
        <Shown reading={useRead('/api/v1/company')}>
          {(company) => <CompanyForm company={company} />}
        </Shown>
      </Section>
      <Shown reading={useRead('/api/v1/company')}>
        {({ merchants }) => <Bookings merchants={merchants} />}
      </Shown>
      <OlderBrowsers />
      {can(me, 'connections.edit') && <SignInServices />}
    </>
  );
}

/** Whether clients can book, for each one who takes the money. */
export function Bookings({ merchants }: { merchants: readonly Schemas['MerchantInfo'][] }) {
  const texts = useMessages().settingsPage;
  return (
    <Section title={texts.bookings}>
      <List>
        {merchants.map(({ merchant_id, name, state }) => (
          <Item
            key={merchant_id}
            actions={state === 'setup' && <GoLive merchant_id={merchant_id} name={name} />}
          >
            {name}
            <Note>{texts.merchantStates[state]}</Note>
          </Item>
        ))}
      </List>
    </Section>
  );
}

function GoLive({ merchant_id, name }: { merchant_id: string; name: string }) {
  const texts = useMessages().settingsPage;
  return (
    <OpenForm label={texts.goLive} title={name}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/company/go-live"
          submit={texts.goLive}
          read={() => ({ merchant_id })}
          onDone={close}
          more={cancel}
        >
          <p>{texts.goLiveWhy}</p>
          <Note>{texts.showStudios}</Note>
        </ActForm>
      )}
    </OpenForm>
  );
}

/** Shows what a colleague saves at once, but not over what someone types here. */
function CompanyForm({ company: newest }: { company: Schemas['CompanyInfo'] }) {
  const texts = useMessages().settingsPage;
  const [company, setCompany] = useState(newest);
  const [isTyped, setIsTyped] = useState(false);
  const isBehind = company.version !== newest.version;
  if (isBehind && !isTyped) {
    setCompany(newest);
  }
  const startAgain = () => {
    setIsTyped(false);
  };
  return (
    <>
      {isBehind && isTyped && (
        <>
          <Note>{texts.changedElsewhere}</Note>
          <Button quiet onPress={startAgain}>
            {texts.showNewest}
          </Button>
        </>
      )}
      <ActForm
        key={company.version}
        path="/api/v1/company/change"
        version={company.version}
        read={(typed, opened) => ({
          name: typed.text('name'),
          default_language: typed.text('default_language'),
          brand: { color: chosen(typed.maybe('brand.color'), company.brand.color) },
          version: opened,
        })}
        onTyped={() => {
          setIsTyped(true);
        }}
        onDone={startAgain}
      >
        <TextField name="name" required label={texts.name} value={company.name} />
        <SelectField
          name="default_language"
          label={texts.defaultLanguage}
          value={company.default_language}
          choices={LANGUAGES(company.default_language)}
        />
        <TextField
          name="brand.color"
          type="color"
          label={texts.color}
          value={company.brand.color ?? USUAL_COLOR}
        />
      </ActForm>
    </>
  );
}

function SignInServices() {
  const texts = useMessages().settingsPage;
  return (
    <Section title={texts.services}>
      <Note>{texts.servicesWhy}</Note>
      <Shown reading={useRead('/api/v1/sign-in-providers')}>
        {({ items }) => (
          <List>
            {items.map((one) => (
              <Item
                key={one.provider}
                actions={
                  <>
                    <OpenForm
                      label={one.client_id == null ? texts.turnOn : texts.change}
                      title={one.name}
                    >
                      {(close, cancel) => (
                        <ServiceForm service={one} onDone={close} cancel={cancel} />
                      )}
                    </OpenForm>
                    {one.client_id != null && (
                      <ActButton
                        path="/api/v1/sign-in-providers/remove"
                        input={{ provider: one.provider }}
                      >
                        {texts.turnOff}
                      </ActButton>
                    )}
                  </>
                }
              >
                {one.name}
              </Item>
            ))}
          </List>
        )}
      </Shown>
    </Section>
  );
}

const readSecret = (typed: Typed, isApple: boolean): Schemas['ServiceSecret'] =>
  isApple
    ? {
        type: 'apple_key',
        team_id: typed.text('secret.team_id'),
        key_id: typed.text('secret.key_id'),
        private_key: typed.exact('secret.private_key'),
      }
    : { type: 'text', secret: typed.text('secret.secret') };

function ServiceForm({
  service,
  onDone,
  cancel,
}: {
  service: Schemas['ProviderInfo'];
  onDone: () => void;
  cancel: React.ReactNode;
}) {
  const texts = useMessages().settingsPage;
  const isApple = service.provider === 'apple';
  return (
    <>
      <p>
        {texts.returnAddress} <code>{service.return_address}</code>
      </p>
      <ActForm
        path="/api/v1/sign-in-providers/set"
        read={(typed) => ({
          provider: service.provider,
          client_id: typed.text('client_id'),
          secret: readSecret(typed, isApple),
        })}
        onDone={onDone}
        more={cancel}
      >
        <TextField
          name="client_id"
          required
          label={texts.clientId}
          value={service.client_id ?? ''}
        />
        {isApple ? (
          <>
            <TextField name="secret.team_id" label={texts.teamId} />
            <TextField name="secret.key_id" label={texts.keyId} />
            <LongTextField name="secret.private_key" label={texts.privateKey} />
          </>
        ) : (
          <TextField name="secret.secret" type="password" label={texts.secret} autoComplete="off" />
        )}
      </ActForm>
    </>
  );
}
