import { Link } from '@tanstack/react-router';
import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { isPercent, toBps } from '../../domain/percent.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { LongTextField, SelectField, TextField } from '../../parts/form.tsx';
import { can, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { Button, Item, List, Note, Onward, Row, Section } from '../../ui/page.tsx';
import { ClauseFields, NEW_CLAUSE } from './clause-fields.tsx';
import { ByFields } from './serve-fields.tsx';
import { readBy, readClauses } from './values.ts';
import { clauseText, useWords } from './words.ts';

type Segment = Schemas['FlagSegmentInfo'];
type SegmentRule = Schemas['SegmentRule'];
const PLACES = [
  'included',
  'excluded',
  'by_rules',
] as const satisfies readonly Schemas['SegmentPlace'][];

export function SegmentsTab() {
  const texts = useMessages().flagsPage;
  const makes = can(useMe(), 'marketing.edit');
  return (
    <Section title={texts.segments}>
      <Onward>
        <Link to="/marketing/flags">{texts.all}</Link>
      </Onward>
      <Note>{texts.segmentsMean}</Note>
      <Shown reading={useRead('/api/v1/flags/segments')}>
        {({ items }) => (
          <>
            {items.length === 0 && <p>{texts.noSegments}</p>}
            <List>
              {items.map((segment) => (
                <Item key={segment.key} actions={makes && <SegmentActions segment={segment} />}>
                  <SegmentWords segment={segment} />
                </Item>
              ))}
            </List>
          </>
        )}
      </Shown>
      {makes && (
        <OpenForm label={texts.makeSegment}>
          {(close, cancel) => <SegmentForm close={close} cancel={cancel} />}
        </OpenForm>
      )}
    </Section>
  );
}

function SegmentWords({ segment }: { segment: Segment }) {
  const { texts, percent } = useWords({ variations: [] });
  const { key, name, description, rules, included, excluded, used_by } = segment;
  return (
    <>
      <strong>{name}</strong>
      <Note>
        {[
          key,
          included > 0 ? texts.includedCount(included) : '',
          excluded > 0 ? texts.excludedCount(excluded) : '',
          used_by.length > 0 ? texts.usedBy(used_by.join(', ')) : texts.usedByNone,
        ]
          .filter(Boolean)
          .join(' · ')}
      </Note>
      {description !== '' && <p>{description}</p>}
      {rules.map((rule) => (
        <p key={JSON.stringify(rule)}>
          {rule.all.map((clause) => clauseText(clause, texts)).join(texts.and) || texts.always}
          {typeof rule.share_bps === 'number' && ` (${percent(rule.share_bps)})`}
        </p>
      ))}
    </>
  );
}

function SegmentActions({ segment }: { segment: Segment }) {
  const texts = useMessages().flagsPage;
  const said = (label: string): string => `${label}: ${segment.name}`;
  const { rules, key } = segment;
  return (
    <>
      <OpenForm label={texts.change} said={said(texts.change)}>
        {(close, cancel) => <SegmentForm segment={segment} close={close} cancel={cancel} />}
      </OpenForm>
      <OpenForm label={texts.addSegmentRule} said={said(texts.addSegmentRule)}>
        {(close, cancel) => (
          <SegmentRuleForm segment={segment} at={rules.length} close={close} cancel={cancel} />
        )}
      </OpenForm>
      {rules.map((rule, at) => (
        <OpenForm
          key={JSON.stringify(rule)}
          label={texts.rule(at + 1)}
          said={said(texts.rule(at + 1))}
        >
          {(close, cancel) => (
            <SegmentRuleForm segment={segment} at={at} close={close} cancel={cancel} />
          )}
        </OpenForm>
      ))}
      <OpenForm label={texts.whoIsIn} said={said(texts.whoIsIn)}>
        {(close, cancel) => <NamedForm segment={segment} close={close} cancel={cancel} />}
      </OpenForm>
      {segment.used_by.length === 0 && (
        <OpenForm label={texts.remove} said={said(texts.remove)}>
          {(close, cancel) => (
            <ActForm
              path="/api/v1/flags/segments/remove"
              version={segment.version}
              submit={texts.remove}
              read={(_, version) => ({ key, version })}
              onDone={close}
              more={cancel}
            >
              <p>{texts.removesSegment}</p>
            </ActForm>
          )}
        </OpenForm>
      )}
    </>
  );
}

interface Opened {
  readonly close: () => void;
  readonly cancel: ReactNode;
}

function SegmentForm({ segment, close, cancel }: Opened & { segment?: Segment }) {
  const texts = useMessages().flagsPage;
  const { fields } = texts.proposed;
  return (
    <ActForm
      path="/api/v1/flags/segments/save"
      version={segment?.version ?? 0}
      read={(typed, version) => ({
        key: segment?.key ?? typed.text('key'),
        name: typed.text('name'),
        description: typed.text('description'),
        rules: segment?.rules ?? [],
        version,
      })}
      onDone={close}
      more={cancel}
    >
      {segment === undefined && (
        <TextField name="key" label={fields.key} hint={texts.flagKeyHint} />
      )}
      <TextField name="name" label={fields.name} value={segment?.name} />
      <LongTextField name="description" label={texts.description} value={segment?.description} />
      {segment === undefined && <Note>{texts.segmentNext}</Note>}
    </ActForm>
  );
}

/** An empty share means all of them. */
const shareOf = (typed: Typed): number | null =>
  typed.text('share') === '' ? null : toBps(typed.text('share'));

function SegmentRuleForm({
  segment,
  at,
  close,
  cancel,
}: Opened & { segment: Segment; at: number }) {
  const texts = useMessages().flagsPage;
  const [removes, setRemoves] = useState(false);
  // As it was when the form opened, like the version.
  const [{ key, name, description, rules }] = useState(segment);
  const rule: SegmentRule | undefined = rules[at];
  const readAll = (typed: Typed): SegmentRule[] => [
    ...rules.slice(0, at),
    ...(removes ? [] : [{ all: readClauses(typed), share_bps: shareOf(typed), by: readBy(typed) }]),
    ...rules.slice(at + 1),
  ];
  return (
    <ActForm
      path="/api/v1/flags/segments/save"
      version={segment.version}
      misfits={(typed) => (isPercent(typed.text('share')) ? [] : ['share'])}
      read={(typed, version) => ({ key, name, description, rules: readAll(typed), version })}
      onDone={close}
      more={
        <>
          {rule !== undefined && (
            <Button
              quiet
              onPress={() => {
                setRemoves(!removes);
              }}
            >
              {removes ? texts.keepsRule : texts.remove}
            </Button>
          )}
          {cancel}
        </>
      }
    >
      {removes ? (
        <p>{texts.removesSegmentRule}</p>
      ) : (
        <>
          <ClauseFields clauses={rule?.all ?? [NEW_CLAUSE]} />
          <TextField
            name="share"
            type="number"
            label={texts.segmentShare}
            hint={texts.segmentShareHint}
            value={typeof rule?.share_bps === 'number' ? rule.share_bps / 100 : undefined}
          />
          <ByFields by={rule?.by} />
        </>
      )}
    </ActForm>
  );
}

const linesOf = (text: string): string[] =>
  text
    .split('\n')
    .map((line) => line.trim())
    .filter((line) => line !== '');

/** Those who are in it, or not, whatever the rules say. */
function NamedForm({ segment, close, cancel }: Opened & { segment: Segment }) {
  const texts = useMessages().flagsPage;
  const { words, fields } = texts.proposed;
  return (
    <>
      <Shown reading={useRead('/api/v1/flags/segments/named', { segment: segment.key })}>
        {({ items, next }) => (
          <>
            {items.length === 0 && <p>{texts.nobodyNamed}</p>}
            <List>
              {items.map(({ kind, key, is_in }) => (
                <Item key={`${kind} ${key}`}>
                  {`${kind} ${key}: ${is_in ? texts.isIn : texts.isOut}`}
                </Item>
              ))}
            </List>
            {typeof next === 'string' && <Note>{texts.moreNamed}</Note>}
          </>
        )}
      </Shown>
      <ActForm
        path="/api/v1/flags/segments/name"
        needs={() => ['keys']}
        read={(typed) => ({
          segment: segment.key,
          kind: typed.text('kind'),
          keys: linesOf(typed.text('keys')),
          place: PLACES.find((one) => one === typed.text('place')) ?? 'included',
          until: null,
        })}
        onDone={close}
        more={<Row>{cancel}</Row>}
      >
        <TextField
          name="kind"
          label={texts.kind}
          value="visitor"
          suggestions={['visitor', 'person']}
        />
        <LongTextField name="keys" label={fields.keys} hint={texts.keysHint} />
        <SelectField
          name="place"
          label={fields.place}
          choices={PLACES.map((one) => [one, words.place[one]])}
        />
      </ActForm>
    </>
  );
}
