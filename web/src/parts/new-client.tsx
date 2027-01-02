import { whoTyped } from '../domain/who-typed.ts';
import { useMessages } from '../i18n/context.ts';
import { ActForm, OpenForm } from './act.tsx';
import { TextField } from './form.tsx';
import { can, useMe } from './me.ts';

/** Writes someone down who is new here, with only what the desk asks. The rest can come later. */
export function NewClient({
  typed,
  onAdded,
}: {
  /** What was looked for, so that nobody types it twice. */
  typed: string;
  onAdded: (person: string) => void;
}) {
  const { clientsPage: texts, deskPage } = useMessages();
  const me = useMe();
  const who = whoTyped(typed);
  return can(me, 'people.edit') ? (
    <div>
      <OpenForm label={deskPage.addThis(typed)} title={texts.add}>
        {(close, cancel) => (
          <ActForm
            path="/api/v1/people/create"
            read={(form) => ({
              details: {
                given_name: form.text('details.given_name'),
                family_name: form.text('details.family_name'),
                pronouns: '',
                born_on: null,
                language: null,
              },
              email: form.maybe('email'),
              phone: form.maybe('phone'),
            })}
            onDone={({ person_id }) => {
              close();
              onAdded(person_id);
            }}
            more={cancel}
          >
            <TextField name="details.given_name" required label={texts.given} value={who.given} />
            <TextField name="details.family_name" label={texts.family} value={who.family} />
            <TextField name="email" type="email" label={texts.email} value={who.email} />
            <TextField
              name="phone"
              type="tel"
              label={texts.phone}
              hint={texts.phoneHint}
              value={who.phone}
            />
          </ActForm>
        )}
      </OpenForm>
    </div>
  ) : null;
}
