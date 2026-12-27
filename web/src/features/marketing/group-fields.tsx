import type { Schemas } from '../../api/client.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { useOffer } from '../../parts/company.ts';
import { ChoicesField, MoreFields, SelectField, TextField } from '../../parts/form.tsx';
import { canFor, useMe } from '../../parts/me.ts';
import { useTags } from '../../parts/tags.ts';
import type { Choice } from '../../ui/field.tsx';
import { Note } from '../../ui/page.tsx';

type Audience = Schemas['CampaignInfo']['audience'];

const EVERYONE: Audience = {
  of: 'studio',
  tag_ids: [],
  without_tag_ids: [],
  service_ids: [],
  visited_within_days: null,
  away_for_days: null,
  first_visit_within_days: null,
  min_visits: null,
  max_visits: null,
  pass_ends_within_days: null,
  max_visits_left: null,
  holds: null,
};

/** What is always asked, and what stands under "more". */
const FIRST = ['visited_within_days', 'away_for_days'] as const;
const REST = [
  'first_visit_within_days',
  'min_visits',
  'max_visits',
  'pass_ends_within_days',
  'max_visits_left',
] as const;
type Count = (typeof FIRST)[number] | (typeof REST)[number];
const COUNTS: readonly Count[] = [...FIRST, ...REST];
const INSIDE = [...REST, 'holds', 'service_ids', 'without_tag_ids'].map(
  (field) => `audience.${field}`,
);

const at = (field: string): string => `audience.${field}`;
const OFS = ['studio', 'company'] as const;
const HOLDS = ['membership', 'pass', 'nothing'] as const;

const countIn = (typed: Typed, field: Count): number | null =>
  typed.text(at(field)) === '' ? null : typed.number(at(field));

export function readGroup(typed: Typed): Audience {
  return {
    of: typed.text(at('of')) === 'company' ? 'company' : 'studio',
    tag_ids: typed.all(at('tag_ids')),
    without_tag_ids: typed.all(at('without_tag_ids')),
    service_ids: typed.all(at('service_ids')),
    visited_within_days: countIn(typed, 'visited_within_days'),
    away_for_days: countIn(typed, 'away_for_days'),
    first_visit_within_days: countIn(typed, 'first_visit_within_days'),
    min_visits: countIn(typed, 'min_visits'),
    max_visits: countIn(typed, 'max_visits'),
    pass_ends_within_days: countIn(typed, 'pass_ends_within_days'),
    max_visits_left: countIn(typed, 'max_visits_left'),
    holds: HOLDS.find((holds) => holds === typed.text(at('holds'))) ?? null,
  };
}

/** What the server could not read, so it could not say which field it is. It says the rest. */
const LARGEST = 65_535;
export const oddCounts = (typed: Typed): string[] =>
  COUNTS.map(at).filter((name) => {
    const text = typed.text(name);
    return !/^\d{0,5}$/.test(text) || Number(text) > LARGEST;
  });

export function GroupFields({
  studio,
  audience = EVERYONE,
}: {
  studio: string;
  audience: Audience | undefined;
}) {
  const texts = useMessages().groupsPage;
  const me = useMe();
  // Whoever works for one studio alone can't write to the clients of the others.
  const ofs = OFS.filter((of) => canFor(me, 'marketing.edit', of === 'company' ? null : studio));
  return (
    <>
      <SelectField
        name={at('of')}
        label={texts.of}
        value={audience.of}
        choices={ofs.map((of) => [of, texts.ofs[of]])}
      />
      <TagsOf field="tag_ids" chosen={audience.tag_ids} />
      <Counts fields={FIRST} audience={audience} />
      <MoreFields title={texts.more} isOpen={asksMore(audience)} fields={INSIDE}>
        <Rest audience={audience} />
      </MoreFields>
    </>
  );
}

const asksMore = (audience: Audience): boolean =>
  REST.some((field) => audience[field] != null) ||
  audience.holds != null ||
  [...audience.service_ids, ...audience.without_tag_ids].length > 0;

function Counts({ fields, audience }: { fields: readonly Count[]; audience: Audience }) {
  const texts = useMessages().groupsPage;
  return fields.map((field) => (
    <TextField
      key={field}
      name={at(field)}
      type="number"
      label={texts.counts[field].label}
      hint={texts.counts[field].hint}
      value={audience[field] ?? undefined}
    />
  ));
}

function Rest({ audience }: { audience: Audience }) {
  const texts = useMessages().groupsPage;
  const { services, nameOf } = useOffer();
  return (
    <>
      <SelectField
        name={at('holds')}
        label={texts.holds}
        value={audience.holds ?? ''}
        choices={[['', texts.holdsAny], ...HOLDS.map((one) => [one, texts.holding[one]] as const)]}
      />
      <Picked
        field="service_ids"
        label={texts.services}
        hint={texts.servicesHint}
        chosen={audience.service_ids}
        choices={services.map(({ service_id }) => [service_id, nameOf(service_id)])}
        unknown={texts.someService}
      />
      <Counts fields={REST} audience={audience} />
      <TagsOf field="without_tag_ids" chosen={audience.without_tag_ids} />
    </>
  );
}

type Named = 'tag_ids' | 'without_tag_ids' | 'service_ids';

/**
 * What to pick from, and what was picked before and is not in it: it was removed, the writer can't
 * see it, or it is not read yet. That stays ticked, so that nothing changes the group unseen.
 */
function Picked({
  field,
  label,
  hint,
  chosen,
  choices,
  unknown,
}: {
  field: Named;
  label: string;
  hint?: string;
  chosen: readonly string[];
  choices: readonly Choice[];
  unknown: string;
}) {
  const others = chosen.filter((id) => !choices.some(([one]) => one === id));
  const all = [...choices, ...others.map((id): Choice => [id, unknown])];
  return all.length === 0 ? null : (
    <ChoicesField
      kind="any"
      name={at(field)}
      label={label}
      hint={hint}
      chosen={chosen}
      choices={all}
    />
  );
}

function TagsOf({
  field,
  chosen,
}: {
  field: 'tag_ids' | 'without_tag_ids';
  chosen: readonly string[];
}) {
  const texts = useMessages().groupsPage;
  const tags = useTags();
  return (
    <Picked
      field={field}
      label={texts.tags[field]}
      chosen={chosen}
      choices={tags.map(({ tag_id, name }) => [tag_id, name])}
      unknown={texts.someTag}
    />
  );
}

/** The group in words, for whoever approves it. */
export function GroupSaid({ audience }: { audience: Audience }) {
  const texts = useMessages().groupsPage;
  const { services, nameOf } = useOffer();
  const tags = useTags();
  const tagNames = (ids: readonly string[]): string[] =>
    ids.map((id) => tags.find(({ tag_id }) => tag_id === id)?.name ?? texts.someTag);
  const classes = audience.service_ids.map((id) =>
    services.some(({ service_id }) => service_id === id) ? nameOf(id) : texts.someService,
  );
  const named = [
    [tagNames(audience.tag_ids), texts.saidTags],
    [tagNames(audience.without_tag_ids), texts.saidWithout],
    [audience.max_visits === 0 ? [] : classes, texts.saidServices],
  ] as const;
  return (
    <Note>
      {[
        texts.ofs[audience.of],
        ...named.filter(([names]) => names.length > 0).map(([names, say]) => say(names.join(', '))),
        ...(audience.max_visits === 0
          ? [texts.saidNever(classes.join(', '), audience.visited_within_days ?? undefined)]
          : []),
        ...saidCounts(audience, texts),
        ...(audience.holds == null ? [] : [texts.holding[audience.holds]]),
      ].join(' · ')}
    </Note>
  );
}

/** Who has not come, to what and since when, is one thing, and is said on its own. */
const NEVER: ReadonlySet<Count> = new Set(['visited_within_days', 'max_visits']);

const saidCounts = (audience: Audience, texts: Messages['groupsPage']): string[] =>
  COUNTS.filter((field) => audience.max_visits !== 0 || !NEVER.has(field)).flatMap((field) => {
    const count = audience[field];
    return count == null ? [] : [texts.counts[field].said(count)];
  });
