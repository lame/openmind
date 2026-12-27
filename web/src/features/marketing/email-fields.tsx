import type { Schemas } from '../../api/client.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { InLanguages, readCopies, untitled } from '../../parts/copy-fields.tsx';
import { ChoicesField, LongTextField, SelectField, TextField } from '../../parts/form.tsx';
import { canFor, useMe } from '../../parts/me.ts';
import { useTags } from '../../parts/tags.ts';
import { Note } from '../../ui/page.tsx';
import { CodeToTell } from './code-to-tell.tsx';
import { PlanField } from './plan-field.tsx';

export type Email = Schemas['CampaignInfo'];

const PATH = 'letters';
const WITHIN = 'audience.visited_within_days';
const AWAY = 'audience.away_for_days';

const shape = (languages: readonly string[]) => ({ path: PATH, languages, title: 'subject' });

const daysIn = (typed: Typed, name: string): number | null =>
  typed.text(name) === '' ? null : typed.number(name);

/** What was typed, but for whom it speaks. */
export function readEmail(
  typed: Typed,
  languages: readonly string[],
): Omit<Schemas['CreateCampaign'], 'studio_id'> {
  return {
    name: typed.text('name'),
    plan_id: typed.maybe('plan_id'),
    audience: {
      of: typed.text('audience.of') === 'company' ? 'company' : 'studio',
      tag_ids: typed.all('audience.tag_ids'),
      visited_within_days: daysIn(typed, WITHIN),
      away_for_days: daysIn(typed, AWAY),
    },
    letters: readCopies(typed, shape(languages), (text) => ({
      subject: text('subject'),
      text: text('text'),
    })),
  };
}

/** What would be lost, or go out half empty, without a word. */
export function missingIn(typed: Typed, languages: readonly string[]): string[] {
  const others = languages.slice(1).map((tag) => `${PATH}.${tag}`);
  return [
    ...untitled(typed, shape(languages), (fields) => [`${fields}.text`]),
    ...others
      .filter((fields) => typed.text(`${fields}.subject`) !== '')
      .map((fields) => `${fields}.text`)
      .filter((name) => typed.text(name) === ''),
  ];
}

/** Days that are no number at all. The server says the rest. */
export const oddDays = (typed: Typed): string[] =>
  [WITHIN, AWAY].filter((name) => !/^\d{0,4}$/.test(typed.text(name)));

export function EmailFields({
  studio,
  email,
  languages,
}: {
  studio: string;
  email?: Email;
  languages: readonly string[];
}) {
  const texts = useMessages().emailsPage;
  return (
    <>
      <TextField
        name="name"
        required
        label={texts.name}
        hint={texts.nameHint}
        value={email?.name}
      />
      <Letters letters={email?.letters ?? {}} languages={languages} />
      <Note>{texts.ends}</Note>
      <CodeToTell />
      <Group studio={studio} audience={email?.audience} />
      <PlanField chosen={email?.plan_id ?? null} isNew={email === undefined} />
    </>
  );
}

function Letters({
  letters,
  languages,
}: {
  letters: Email['letters'];
  languages: readonly string[];
}) {
  const texts = useMessages().emailsPage;
  return (
    <InLanguages path={PATH} languages={languages}>
      {({ tag, fields, label }) => (
        <>
          <TextField
            name={`${fields}.subject`}
            required={fields === PATH}
            label={label(texts.subject)}
            hint={fields === PATH ? undefined : texts.otherHint}
            value={letters[tag]?.subject}
          />
          <LongTextField
            name={`${fields}.text`}
            required={fields === PATH}
            label={label(texts.text)}
            hint={fields === PATH ? texts.textHint : undefined}
            value={letters[tag]?.text}
          />
        </>
      )}
    </InLanguages>
  );
}

const OFS = ['studio', 'company'] as const;

function Group({ studio, audience }: { studio: string; audience: Email['audience'] | undefined }) {
  const texts = useMessages().emailsPage;
  const me = useMe();
  // Whoever works for one studio alone can't write to the clients of the others.
  const ofs = OFS.filter((of) => canFor(me, 'marketing.edit', of === 'company' ? null : studio));
  return (
    <>
      <SelectField
        name="audience.of"
        label={texts.of}
        value={audience?.of}
        choices={ofs.map((of) => [of, texts.ofs[of]])}
      />
      <TagsOf chosen={audience?.tag_ids ?? []} />
      <TextField
        name={WITHIN}
        type="number"
        label={texts.within}
        hint={texts.withinHint}
        value={audience?.visited_within_days ?? undefined}
      />
      <TextField
        name={AWAY}
        type="number"
        label={texts.away}
        hint={texts.awayHint}
        value={audience?.away_for_days ?? undefined}
      />
    </>
  );
}

/** Those that the writer can't see stay as they are, so that no change makes the group larger. */
function TagsOf({ chosen }: { chosen: readonly string[] }) {
  const texts = useMessages().emailsPage;
  const tags = useTags();
  const hidden = chosen.filter((id) => !tags.some(({ tag_id }) => tag_id === id));
  return (
    <>
      {tags.length > 0 && (
        <ChoicesField
          kind="any"
          name="audience.tag_ids"
          label={texts.tags}
          chosen={chosen}
          choices={tags.map(({ tag_id, name }) => [tag_id, name])}
        />
      )}
      {hidden.map((id) => (
        <input key={id} type="hidden" name="audience.tag_ids" value={id} />
      ))}
      {hidden.length > 0 && <Note>{texts.hiddenTags}</Note>}
    </>
  );
}
