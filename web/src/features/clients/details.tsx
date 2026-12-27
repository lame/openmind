import type { Schemas } from '../../api/client.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { SelectField, TextField } from '../../parts/form.tsx';

type Details = Schemas['PersonDetails'];

const LANGUAGES = [
  ['en', 'English'],
  ['es', 'Español'],
] as const;

export const readDetails = (typed: Typed): Details => ({
  given_name: typed.text('details.given_name'),
  family_name: typed.text('details.family_name'),
  pronouns: typed.text('details.pronouns'),
  born_on: typed.maybe('details.born_on'),
  language: typed.maybe('details.language'),
});

export function DetailFields({ now }: { now?: Details }) {
  const texts = useMessages().clientsPage;
  const language = now?.language ?? '';
  const isOther = language !== '' && !LANGUAGES.some(([tag]) => tag === language);
  return (
    <>
      <TextField name="details.given_name" required label={texts.given} value={now?.given_name} />
      <TextField name="details.family_name" label={texts.family} value={now?.family_name} />
      <TextField name="details.pronouns" label={texts.pronouns} value={now?.pronouns} />
      <TextField
        name="details.born_on"
        type="date"
        label={texts.bornOn}
        value={now?.born_on ?? ''}
      />
      <SelectField
        name="details.language"
        label={texts.language}
        value={language}
        choices={[
          ['', texts.noLanguage],
          ...LANGUAGES,
          ...(isOther ? [[language, language] as const] : []),
        ]}
      />
    </>
  );
}

export const readNewClient = (typed: Typed): Schemas['CreatePerson'] => ({
  details: readDetails(typed),
  email: typed.maybe('email'),
  phone: typed.maybe('phone'),
});

export function NewClientFields() {
  const texts = useMessages().clientsPage;
  return (
    <>
      <DetailFields />
      <TextField name="email" type="email" label={texts.email} />
      <TextField name="phone" type="tel" label={texts.phone} hint={texts.phoneHint} />
    </>
  );
}
