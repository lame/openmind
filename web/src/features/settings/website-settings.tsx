import type { ReactNode } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { LongTextField, SelectField, TextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Tick } from '../../ui/field.tsx';
import { Button, Item, List, Note, Row, Section } from '../../ui/page.tsx';

type Site = Schemas['SiteInfo'];

/** What a link asks the owner to add. Whoever builds the website, such as an assistant, sends it. */
export interface AskedSite {
  readonly name: string;
  readonly origins: readonly string[];
  readonly returns: readonly string[];
  readonly sign_in: boolean;
  readonly payment: boolean;
}

/** The studio's own websites, and what a visitor may do on them. */
export function WebsiteSettings({
  asked,
  onAnswered,
}: {
  asked: AskedSite | undefined;
  onAnswered: () => void;
}) {
  const texts = useMessages().websitesPage;
  return (
    <Section title={texts.title}>
      <Note>{texts.why}</Note>
      <Shown reading={useRead('/api/v1/sites')}>
        {({ items }) => (
          <>
            {asked !== undefined && <Asked asked={asked} sites={items} onAnswered={onAnswered} />}
            {items.length === 0 ? (
              <Note>{texts.none}</Note>
            ) : (
              <List>
                {items.map((site) => (
                  <OneSite key={site.site_id} site={site} />
                ))}
              </List>
            )}
          </>
        )}
      </Shown>
      <OpenForm label={texts.add}>
        {(close, cancel) => <NewSite onDone={close} more={cancel} />}
      </OpenForm>
    </Section>
  );
}

/** The link only fills the form in. The owner still reads it and presses the button. */
function Asked({
  asked,
  sites,
  onAnswered,
}: {
  asked: AskedSite;
  sites: readonly Site[];
  onAnswered: () => void;
}) {
  const texts = useMessages().websitesPage;
  const known = sites.find(({ origins }) =>
    origins.some(({ origin }) => asked.origins.includes(origin)),
  );
  return (
    <Section title={texts.asked}>
      {known === undefined ? (
        <>
          <p>{texts.askedWhy}</p>
          <List>
            {[...asked.origins, ...asked.returns].map((address) => (
              <Item key={address}>{address}</Item>
            ))}
          </List>
          <NewSite
            asked={asked}
            onDone={onAnswered}
            more={
              <Button quiet onPress={onAnswered}>
                {texts.notThis}
              </Button>
            }
          />
        </>
      ) : (
        <>
          <p>{texts.isThere(known.name)}</p>
          <Row>
            <Button quiet onPress={onAnswered}>
              {texts.understood}
            </Button>
          </Row>
        </>
      )}
    </Section>
  );
}

/** Nothing can be sent before the studios are there, or it would count for all of them unasked. */
function NewSite({
  asked,
  onDone,
  more,
}: {
  asked?: AskedSite;
  onDone: () => void;
  more: ReactNode;
}) {
  const texts = useMessages().websitesPage;
  return (
    <Shown reading={useRead('/api/v1/studios')}>
      {({ items }) => (
        <ActForm
          path="/api/v1/sites/create"
          read={(typed) => ({ studio_id: typed.maybe('studio_id'), ...readSite(typed) })}
          marks={MARKS}
          submit={texts.add}
          onDone={onDone}
          more={more}
        >
          <SiteFields site={asked}>
            <WhichStudio studios={items} />
          </SiteFields>
        </ActForm>
      )}
    </Shown>
  );
}

const MARKS = { 'allows.payment': ['payment'] };

/** One address on each line. */
const linesOf = (text: string): string[] =>
  text
    .split(/\s+/)
    // Whoever copies the address of a page gets the "/" with it.
    .map((line) => line.replace(/\/$/, ''))
    .filter((line) => line !== '');

const readSite = (typed: Typed) => ({
  name: typed.text('name'),
  origins: linesOf(typed.text('origins')),
  returns: typed
    .text('returns')
    .split(/\s+/)
    .filter((line) => line !== ''),
  allows: { sign_in: typed.isOn('sign_in'), payment: typed.isOn('payment') },
});

function SiteFields({ site, children }: { site?: AskedSite | undefined; children?: ReactNode }) {
  const texts = useMessages().websitesPage;
  return (
    <>
      <TextField name="name" required label={texts.name} hint={texts.nameHint} value={site?.name} />
      {children}
      <LongTextField
        name="origins"
        required
        label={texts.origins}
        hint={texts.originsHint}
        value={site?.origins.join('\n')}
      />
      <Tick name="sign_in" label={texts.signsIn} on={site?.sign_in ?? true} />
      <Tick name="payment" label={texts.pays} on={site?.payment ?? true} />
      <Note>{texts.trust}</Note>
      <LongTextField
        name="returns"
        label={texts.returns}
        hint={texts.returnsHint}
        value={site?.returns.join('\n')}
      />
    </>
  );
}

function WhichStudio({ studios }: { studios: readonly { studio_id: string; name: string }[] }) {
  const texts = useMessages().websitesPage;
  return studios.length < 2 ? null : (
    <SelectField
      name="studio_id"
      label={texts.studio}
      choices={[['', texts.all], ...studios.map((one) => [one.studio_id, one.name] as const)]}
    />
  );
}

const factsOf = ({ allows, origins }: Site, texts: Messages['websitesPage']): string[] => {
  const may = [allows.sign_in ? texts.maySignIn : '', allows.payment ? texts.mayPay : ''];
  const short = origins.filter(({ keeps_sign_in }) => !keeps_sign_in);
  return [
    ...(allows.sign_in ? may : [texts.onlyShows]),
    allows.sign_in && short.length > 0 ? texts.dayOnly : '',
  ].filter((fact) => fact !== '');
};

function OneSite({ site }: { site: Site }) {
  const messages = useMessages();
  const texts = messages.websitesPage;
  const { site_id, name, origins, returns, allows, version } = site;
  return (
    <Item
      actions={
        <>
          <OpenForm label={messages.settingsPage.change} said={texts.changeThis(name)}>
            {(close, cancel) => (
              <ActForm
                path="/api/v1/sites/change"
                version={version}
                read={(typed, opened) => ({ site_id, version: opened, ...readSite(typed) })}
                marks={MARKS}
                onDone={close}
                more={cancel}
              >
                <SiteFields
                  site={{ name, returns, origins: origins.map(({ origin }) => origin), ...allows }}
                />
              </ActForm>
            )}
          </OpenForm>
          <OpenForm label={texts.remove} said={texts.removeThis(name)}>
            {(close, cancel) => (
              <ActForm
                path="/api/v1/sites/remove"
                read={() => ({ site_id })}
                submit={texts.remove}
                onDone={close}
                more={cancel}
              >
                <p>{texts.removes}</p>
              </ActForm>
            )}
          </OpenForm>
        </>
      }
    >
      <strong>{name}</strong>
      {origins.map(({ origin }) => (
        <div key={origin}>{origin}</div>
      ))}
      <Note>{factsOf(site, texts).join(' · ')}</Note>
    </Item>
  );
}
