import { Link } from '@tanstack/react-router';
import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { parted } from '../../domain/find.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { LongTextField, SelectField, TextField } from '../../parts/form.tsx';
import { can, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { Tick } from '../../ui/field.tsx';
import { Badge, Item, List, Note, Onward, Section } from '../../ui/page.tsx';

type Metric = Schemas['MetricInfo'];
type Counting = Schemas['MetricCounting'];

const KINDS = [
  'happened',
  'how_often',
  'amount',
  'steps',
] as const satisfies readonly Counting['type'][];
/** Those that Openmind itself says. */
const OWN = ['class-booked', 'order-paid'];

export function MetricsTab() {
  const texts = useMessages().flagsPage;
  const makes = can(useMe(), 'marketing.edit');
  return (
    <Section title={texts.metrics}>
      <Onward>
        <Link to="/marketing/flags">{texts.all}</Link>
      </Onward>
      <Note>{texts.metricsMean}</Note>
      <Shown reading={useRead('/api/v1/flags/metrics')}>
        {({ items }) => (
          <>
            {items.length === 0 && <p>{texts.noMetrics}</p>}
            <List>
              {items.map((metric) => (
                <Item
                  key={metric.key}
                  actions={
                    makes && (
                      <OpenForm label={texts.change} said={`${texts.change}: ${metric.name}`}>
                        {(close, cancel) => (
                          <ChangeMetric metric={metric} close={close} cancel={cancel} />
                        )}
                      </OpenForm>
                    )
                  }
                >
                  <MetricWords metric={metric} />
                </Item>
              ))}
            </List>
          </>
        )}
      </Shown>
      {makes && (
        <OpenForm label={texts.makeMetric}>
          {(close, cancel) => <CreateMetric close={close} cancel={cancel} />}
        </OpenForm>
      )}
    </Section>
  );
}

function MetricWords({ metric }: { metric: Metric }) {
  const texts = useMessages().flagsPage;
  const { key, name, description, is_archived, measure } = metric;
  const { counting, more_is_better, hours } = measure;
  const events = counting.type === 'steps' ? counting.events.join(texts.thenNext) : counting.event;
  return (
    <>
      <strong>{name}</strong> {is_archived && <Badge>{texts.proposed.fields.is_archived}</Badge>}
      <Note>
        {[
          key,
          `${texts.proposed.kinds[counting.type]}: ${events}`,
          more_is_better ? texts.moreIsBetter : texts.lessIsBetter,
          texts.within(hours),
        ].join(' · ')}
      </Note>
      {description !== '' && <p>{description}</p>}
    </>
  );
}

function readCounting(typed: Typed): Counting {
  const event = typed.text('event');
  switch (typed.text('counting')) {
    case 'how_often':
      return { type: 'how_often', event };
    case 'amount':
      return {
        type: 'amount',
        event,
        of: typed.text('of') === 'average' ? 'average' : 'total',
        nothing_is_zero: typed.isOn('nothing_is_zero'),
        percentile:
          typed.text('percentile') === '' ? null : Math.min(typed.number('percentile'), 255),
      };
    case 'steps':
      return { type: 'steps', events: parted(typed.text('event')) };
    default:
      return { type: 'happened', event };
  }
}

const MARKS = {
  'counting.event': ['event'],
  'counting.percentile': ['percentile'],
};

function CreateMetric({ close, cancel }: { close: () => void; cancel: ReactNode }) {
  const texts = useMessages().flagsPage;
  const { fields, kinds } = texts.proposed;
  const [kind, setKind] = useState<string>('happened');
  return (
    <ActForm
      path="/api/v1/flags/metrics/create"
      marks={MARKS}
      wholes={['hours']}
      read={(typed) => ({
        key: typed.text('key'),
        name: typed.text('name'),
        description: typed.text('description'),
        measure: {
          counting: readCounting(typed),
          more_is_better: typed.text('better') === 'more',
          hours: typed.number('hours'),
        },
      })}
      onDone={close}
      more={cancel}
    >
      <TextField name="key" label={fields.key} hint={texts.flagKeyHint} />
      <TextField name="name" label={fields.name} />
      <LongTextField name="description" label={texts.description} />
      <SelectField
        name="counting"
        label={fields.counting}
        value={kind}
        choices={KINDS.map((one) => [one, kinds[one]])}
        onPick={setKind}
      />
      <TextField
        name="event"
        label={kind === 'steps' ? fields.events : fields.event}
        hint={kind === 'steps' ? texts.eventsHint : texts.eventHint}
        suggestions={OWN}
      />
      {kind === 'amount' && <AmountFields />}
      <SelectField
        name="better"
        label={texts.whichIsBetter}
        choices={[
          ['more', texts.moreIsBetter],
          ['less', texts.lessIsBetter],
        ]}
      />
      <TextField
        name="hours"
        type="number"
        label={fields.hours}
        hint={texts.hoursHint}
        value={168}
      />
      <Note>{texts.countsForEver}</Note>
    </ActForm>
  );
}

function AmountFields() {
  const { proposed, percentileHint } = useMessages().flagsPage;
  const { fields, words } = proposed;
  return (
    <>
      <SelectField
        name="of"
        label={fields.of}
        choices={[
          ['total', words.of.total],
          ['average', words.of.average],
        ]}
      />
      <Tick name="nothing_is_zero" label={fields.nothing_is_zero} on />
      <TextField name="percentile" type="number" label={fields.percentile} hint={percentileHint} />
    </>
  );
}

function ChangeMetric({
  metric,
  close,
  cancel,
}: {
  metric: Metric;
  close: () => void;
  cancel: ReactNode;
}) {
  const texts = useMessages().flagsPage;
  return (
    <ActForm
      path="/api/v1/flags/metrics/change"
      version={metric.version}
      read={(typed, version) => ({
        key: metric.key,
        name: typed.text('name'),
        description: typed.text('description'),
        is_archived: typed.isOn('is_archived'),
        version,
      })}
      onDone={close}
      more={cancel}
    >
      <TextField name="name" label={texts.proposed.fields.name} value={metric.name} />
      <LongTextField name="description" label={texts.description} value={metric.description} />
      <Tick name="is_archived" label={texts.proposed.fields.is_archived} on={metric.is_archived} />
      <Note>{texts.countsForEver}</Note>
    </ActForm>
  );
}
