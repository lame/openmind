import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { tagOf } from '../../domain/tag.ts';
import type { Typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { SelectField, TextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Alert, Button, Note, Row, Section } from '../../ui/page.tsx';
import { codeOf, QrCode } from '../../ui/qr-code.tsx';
import { CodeField } from './codes.tsx';
import { CopyButton } from '../../parts/copy-button.tsx';
import { type RowForm, Rows } from './rows.tsx';

type ShortLink = Schemas['ShortLinkInfo'];

/** Where a link can stand, and what analytics call that kind of place. */
const MEDIUMS = {
  instagram: 'social',
  facebook: 'social',
  tiktok: 'social',
  youtube: 'social',
  email: 'email',
  poster: 'print',
  flyer: 'print',
  website: 'web',
} as const;
const PLACES = [
  'instagram',
  'facebook',
  'tiktok',
  'youtube',
  'email',
  'poster',
  'flyer',
  'website',
] as const;
const ELSEWHERE = 'other';

/** Such as "Instagram". A place that someone named keeps that name. */
export function usePlaceName(): (source: string, medium: string) => string {
  const texts = useMessages().marketingPage;
  return (source, medium) => {
    const place = PLACES.find((one) => one === source && MEDIUMS[one] === medium);
    if (source === 'code' && medium === 'code') {
      return texts.byCode;
    }
    if (source === ELSEWHERE) {
      return texts.elsewhere;
    }
    if (place !== undefined) {
      return texts.places[place];
    }
    return medium === ELSEWHERE ? source : `${source} · ${medium}`;
  };
}

/** The short links of a plan. They count how often they are opened. */
export function PlanLinks({ planId }: { planId: string }) {
  const texts = useMessages().marketingPage;
  const placeName = usePlaceName();
  const forms = useForms();
  return (
    <Section title={texts.links}>
      <Note>{texts.linksMean}</Note>
      <Shown reading={useRead('/api/v1/marketing/links')}>
        {({ items }) => {
          const links = items.filter(({ plan_id }) => plan_id === planId);
          const nameOf = ({ code, source, medium }: ShortLink) => {
            const name = placeName(source, medium);
            const isAlone = links.every((one) => one.code === code || one.source !== source);
            return isAlone ? name : `${name} (${code})`;
          };
          return (
            <Rows
              rows={links}
              idOf={({ code }) => code}
              nameOf={nameOf}
              empty={texts.noLinks}
              forms={() => forms}
            >
              {(link) => <LinkFacts link={link} name={nameOf(link)} />}
            </Rows>
          );
        }}
      </Shown>
      <OpenForm label={texts.addLink}>
        {(close, cancel) => (
          <ActForm
            path="/api/v1/marketing/links/create"
            read={(typed) => ({
              ...readPlace(typed),
              target: typed.text('target'),
              plan_id: planId,
              discount_id: typed.maybe('discount_id'),
            })}
            onDone={close}
            more={cancel}
          >
            <NewLinkFields />
          </ActForm>
        )}
      </OpenForm>
    </Section>
  );
}

function readPlace(typed: Typed): { source: string; medium: string } {
  const place = PLACES.find((one) => one === typed.text('place'));
  return place === undefined
    ? { source: tagOf(typed.text('source')), medium: ELSEWHERE }
    : { source: place, medium: MEDIUMS[place] };
}

function NewLinkFields() {
  const texts = useMessages().marketingPage;
  const { origin } = usePlatform();
  const [place, setPlace] = useState<string>(PLACES[0]);
  return (
    <>
      <SelectField
        name="place"
        label={texts.stands}
        value={place}
        choices={[
          ...PLACES.map((one) => [one, texts.places[one]] as const),
          [ELSEWHERE, texts.elsewhere],
        ]}
        onPick={setPlace}
      />
      {place === ELSEWHERE && <TextField name="source" required label={texts.placeName} />}
      <TextField
        name="target"
        required
        label={texts.leadsTo}
        hint={texts.leadsToHint}
        value={`${origin}/`}
      />
      <CodeField />
    </>
  );
}

function LinkFacts({ link, name }: { link: ShortLink; name: string }) {
  const { marketingPage: texts, codesPage } = useMessages();
  const { link: address, target, clicks, discount_code } = link;
  const language = useLanguage();
  return (
    <>
      <strong>{name}</strong>
      <Note>{address}</Note>
      <Note>
        {texts.leads(target)} · {texts.opened(clicks, clicks.toLocaleString(language))}
        {discount_code != null && ` · ${codesPage.linkBrings(discount_code)}`}
      </Note>
      <CopyButton text={address} label={texts.copyLink} said={`${texts.copyLink}: ${name}`} />
    </>
  );
}

function useForms(): readonly RowForm<ShortLink>[] {
  const texts = useMessages().marketingPage;
  return [
    { label: texts.qrCode, show: (link, close) => <Code link={link} close={close} /> },
    {
      label: texts.leadElsewhere,
      show: (link, close, cancel) => <LeadElsewhere link={link} close={close} cancel={cancel} />,
    },
  ];
}

function Code({ link: { link, code }, close }: { link: ShortLink; close: () => void }) {
  const texts = useMessages().marketingPage;
  const { saveCode } = usePlatform();
  const [worked, setWorked] = useState(true);
  return (
    <>
      <QrCode text={link} label={texts.qrCodeOf(link)} />
      <p>{link}</p>
      {!worked && <Alert>{texts.codeNotSaved}</Alert>}
      <Row>
        <Button onPress={() => void saveCode(codeOf(link), `qr-${code}.png`).then(setWorked)}>
          {texts.saveCode}
        </Button>
        <Button quiet onPress={close}>
          {texts.goBack}
        </Button>
      </Row>
    </>
  );
}

function LeadElsewhere({
  link: { code, target },
  close,
  cancel,
}: {
  link: ShortLink;
  close: () => void;
  cancel: ReactNode;
}) {
  const texts = useMessages().marketingPage;
  return (
    <ActForm
      path="/api/v1/marketing/links/change"
      read={(typed) => ({ code, target: typed.text('target') })}
      onDone={close}
      more={cancel}
    >
      <p>{texts.leadsElsewhere}</p>
      <TextField
        name="target"
        required
        label={texts.leadsTo}
        hint={texts.leadsToHint}
        value={target}
      />
    </ActForm>
  );
}
