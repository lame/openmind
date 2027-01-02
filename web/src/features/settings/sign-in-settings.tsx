import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { LongTextField, TextField } from '../../parts/form.tsx';
import { can, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { Item, List, Note, Section } from '../../ui/page.tsx';
import { OlderBrowsers } from './older-browsers.tsx';

/** With what people come in: accounts that they have elsewhere, and how old their browser may be. */
export function SignInSettings() {
  return (
    <>
      {can(useMe(), 'connections.edit') && <SignInServices />}
      <OlderBrowsers />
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
