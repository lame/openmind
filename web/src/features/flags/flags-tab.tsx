import { Link } from '@tanstack/react-router';
import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { isFound } from '../../domain/find.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { SelectField, TextField } from '../../parts/form.tsx';
import { can, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { Input, Tick } from '../../ui/field.tsx';
import { Badge, Item, List, Note, Row, Section, Stack } from '../../ui/page.tsx';
import { AboutFields, purposeOf, tagsOf, VariationFields } from './flag-fields.tsx';
import { type Flag, misfitsIn, readVariations, wasSet } from './values.ts';
import { useWords } from './words.ts';

type Kind = Schemas['ValueKind'];
const KINDS = ['switch', 'text', 'number', 'data'] as const satisfies readonly Kind[];
const kindOf = (text: string): Kind => KINDS.find((one) => one === text) ?? 'switch';

export function FlagsTab() {
  const texts = useMessages().flagsPage;
  const [sought, setSought] = useState('');
  const makes = can(useMe(), 'marketing.edit');
  return (
    <Section title={texts.title}>
      <Stack>
        <Note>{texts.mean}</Note>
        <Row>
          <Link to="/marketing/segments">{texts.segments}</Link>
          <Link to="/marketing/metrics">{texts.metrics}</Link>
        </Row>
        <Input name="sought" type="search" label={texts.find} onType={setSought} />
        <Shown reading={useRead('/api/v1/flags')}>
          {({ items }) => <Flags all={items} sought={sought} />}
        </Shown>
        {makes && (
          <OpenForm label={texts.make}>
            {(close, cancel) => <CreateFlag close={close} cancel={cancel} />}
          </OpenForm>
        )}
      </Stack>
    </Section>
  );
}

const ORDER = { active: 0, deprecated: 1, archived: 2 } as const;

function Flags({ all, sought }: { all: readonly Flag[]; sought: string }) {
  const texts = useMessages().flagsPage;
  const found = all
    .filter(({ key, name, tags }) => isFound(sought, [key, name, ...tags]))
    .toSorted(
      (one, other) => ORDER[one.state] - ORDER[other.state] || one.name.localeCompare(other.name),
    );
  if (found.length === 0) {
    return <p>{all.length === 0 ? texts.none : texts.notFound}</p>;
  }
  return (
    <List>
      {found.map((flag) => (
        <Item key={flag.key}>
          <OneFlag flag={flag} />
        </Item>
      ))}
    </List>
  );
}

function OneFlag({ flag }: { flag: Flag }) {
  const { texts } = useWords(flag);
  const { state, purpose } = flag;
  return (
    <>
      <Link to="/marketing/flags/$flag" params={{ flag: flag.key }}>
        <strong>{flag.name}</strong>
      </Link>{' '}
      {state === 'active' ? null : <Badge>{texts.proposed.words.state[state]}</Badge>}
      <Note>{[flag.key, texts.proposed.words.purpose[purpose], ...flag.tags].join(' · ')}</Note>
      {state !== 'archived' && <Live flag={flag} />}
      {flag.can_go && <Note>{texts.canGo}</Note>}
    </>
  );
}

/** What visitors get now. */
function Live({ flag }: { flag: Flag }) {
  const { texts, serveText, name } = useWords(flag);
  const { setting } = flag.live;
  if (!wasSet(flag.live)) {
    return <Note>{texts.neverSet}</Note>;
  }
  return (
    <p>
      <Badge {...(setting.is_on && { look: 'good' })}>{setting.is_on ? texts.on : texts.off}</Badge>{' '}
      {setting.is_on ? serveText(setting.otherwise) : name(setting.off)}
    </p>
  );
}

function CreateFlag({ close, cancel }: { close: () => void; cancel: ReactNode }) {
  const texts = useMessages().flagsPage;
  const [kind, setKind] = useState<Kind>('switch');
  const approves = can(useMe(), 'marketing.approve');
  return (
    <ActForm
      path="/api/v1/flags/create"
      misfits={(typed) => (kind === 'switch' ? [] : misfitsIn(typed, kind))}
      read={(typed) => ({
        key: typed.text('key'),
        name: typed.text('name'),
        description: typed.text('description'),
        purpose: purposeOf(typed),
        value_kind: kind,
        variations: kind === 'switch' ? [] : readVariations(typed, kind),
        for_sites: typed.isOn('for_sites'),
        tags: tagsOf(typed),
      })}
      onDone={close}
      more={cancel}
    >
      <TextField name="key" label={texts.proposed.fields.key} hint={texts.flagKeyHint} />
      <AboutFields />
      <SelectField
        name="value_kind"
        label={texts.proposed.fields.value_kind}
        value={kind}
        choices={KINDS.map((one) => [one, texts.proposed.words.value_kind[one]])}
        onPick={(value) => {
          setKind(kindOf(value));
        }}
      />
      {kind !== 'switch' && <VariationFields key={kind} kind={kind} />}
      {approves ? (
        <>
          <Tick name="for_sites" label={texts.proposed.fields.for_sites} on={false} />
          <Note>{texts.forSitesMeans}</Note>
        </>
      ) : (
        <Note>{texts.sitesNeedApprover}</Note>
      )}
    </ActForm>
  );
}
