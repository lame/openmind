import { useAct, useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { Failed } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Select } from '../../ui/field.tsx';
import { Note, Section } from '../../ui/page.tsx';

const HOURS = [1, 2, 4, 12, 24, 48, 168] as const;

/** When someone wants to be reminded of a visit. */
export function RemindersOf({ person }: { person: string }) {
  const texts = useMessages().bookingPage;
  return (
    <Section title={texts.reminders}>
      <Note>{texts.remindersWhy}</Note>
      <Shown reading={useRead('/api/v1/me/reminders', { person_id: person })}>
        {({ hours_before }) => <Choose person={person} now={hours_before ?? null} />}
      </Shown>
    </Section>
  );
}

function Choose({ person, now }: { person: string; now: number | null }) {
  const messages = useMessages();
  const texts = messages.bookingPage;
  const acting = useAct('/api/v1/me/reminders/set');
  // Another program may have chosen a time that is not in the list.
  const hours = [...new Set([...HOURS, ...(now === null || now === 0 ? [] : [now])])];
  const choose = (value: string) => {
    void acting.act({ person_id: person, hours_before: value === '' ? null : Number(value) });
  };
  return (
    <>
      <Select
        name="hours_before"
        label={texts.remindMe}
        value={now === null ? '' : String(now)}
        choices={[
          ['', texts.asStudio],
          ...hours
            .sort((one, other) => one - other)
            .map((one) => [String(one), texts.hoursBefore(one)] as const),
          ['0', texts.never],
        ]}
        onPick={choose}
      />
      <Failed failure={acting.failure} />
    </>
  );
}
