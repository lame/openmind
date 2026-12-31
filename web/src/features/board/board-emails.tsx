import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useAct, useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { Failed } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Choices } from '../../ui/field.tsx';
import { Section } from '../../ui/page.tsx';

type Choice = Schemas['BoardEmailChoice'];

/** Which emails about the board the reader gets. */
export function BoardEmails() {
  return (
    <Section title={useMessages().boardPage.emails}>
      <Shown isQuiet reading={useRead('/api/v1/me/board-emails')}>
        {(choice) => <Choose choice={choice} />}
      </Shown>
    </Section>
  );
}

function Choose({ choice }: { choice: Choice }) {
  const texts = useMessages().boardPage;
  const acting = useAct('/api/v1/me/board-emails/set');
  // The boxes show what was chosen at once, and what is saved again once that was refused.
  const [wanted, setWanted] = useState<Choice | null>(null);
  const { own, team = null } = wanted ?? choice;
  const choose = async (next: Choice) => {
    setWanted(next);
    await acting.act({ own: next.own, team: next.team ?? true });
    setWanted(null);
  };
  return (
    <>
      <Choices
        name="emails"
        kind="any"
        label={texts.emailsWhich}
        chosen={[...(own ? ['own'] : []), ...(team === true ? ['team'] : [])]}
        choices={[
          ['own', texts.emailsOwn],
          ...(team === null ? [] : [['team', texts.emailsTeam] as const]),
        ]}
        holds
        onPick={(one) => {
          if (!acting.busy) {
            void choose(one === 'own' ? { own: !own, team } : { own, team: team !== true });
          }
        }}
      />
      <Failed failure={acting.failure} />
    </>
  );
}
