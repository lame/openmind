import type { Schemas } from '../../api/client.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { InLanguages, readCopies, untitled } from '../../parts/copy-fields.tsx';
import { LongTextField, TextField } from '../../parts/form.tsx';
import { Note } from '../../ui/page.tsx';
import { CodeToTell } from './code-to-tell.tsx';
import { EmailPictures } from './email-pictures.tsx';
import { GroupFields, readGroup } from './group-fields.tsx';
import { PlanField } from './plan-field.tsx';

export type Email = Schemas['CampaignInfo'];

const PATH = 'letters';

const shape = (languages: readonly string[]) => ({ path: PATH, languages, title: 'subject' });

/** What was typed, but for whom it speaks. */
export function readEmail(
  typed: Typed,
  languages: readonly string[],
): Omit<Schemas['CreateCampaign'], 'studio_id'> {
  return {
    name: typed.text('name'),
    plan_id: typed.maybe('plan_id'),
    audience: readGroup(typed),
    letters: readCopies(typed, shape(languages), (text) => ({
      subject: text('subject'),
      text: text('text'),
    })),
    pictures: typed.all('pictures'),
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
      <EmailPictures pictures={email?.pictures ?? []} />
      <Note>{texts.ends}</Note>
      <CodeToTell />
      <GroupFields studio={studio} audience={email?.audience} />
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
