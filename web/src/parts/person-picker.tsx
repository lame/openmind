import { useState } from 'react';
import type { Schemas } from '../api/client.ts';
import { useRead } from '../api/hooks.ts';
import { fullName } from '../domain/names.ts';
import { useMessages } from '../i18n/context.ts';
import { Input } from '../ui/field.tsx';
import { Button, Item, List, Note, Row } from '../ui/page.tsx';
import { Shown } from './shown.tsx';

type Person = Schemas['PersonLine'];

/** Finds one person by name, email or phone. */
export function PersonPicker({
  label,
  onPick,
}: {
  label: string;
  onPick: (person: Person) => void;
}) {
  const texts = useMessages().settingsPage;
  const [search, setSearch] = useState('');
  return (
    <>
      <form
        role="search"
        onSubmit={(event) => {
          event.preventDefault();
          const typed = new FormData(event.currentTarget).get('search');
          setSearch(typeof typed === 'string' ? typed.trim() : '');
        }}
      >
        <Input name="search" label={label} />
        <Row>
          <Button quiet>{texts.search}</Button>
        </Row>
      </form>
      {search !== '' && <Found search={search} onPick={onPick} />}
    </>
  );
}

function Found({ search, onPick }: { search: string; onPick: (person: Person) => void }) {
  const texts = useMessages().settingsPage;
  return (
    <Shown reading={useRead('/api/v1/people', { search, limit: 10 })}>
      {({ items }) =>
        items.length === 0 ? (
          <Note>{texts.nobody}</Note>
        ) : (
          <List>
            {items.map((person) => (
              <Item
                key={person.person_id}
                actions={
                  <Button
                    quiet
                    onPress={() => {
                      onPick(person);
                    }}
                  >
                    {texts.pick}
                  </Button>
                }
              >
                {fullName(person)}
                {person.email != null && <Note>{person.email}</Note>}
              </Item>
            ))}
          </List>
        )
      }
    </Shown>
  );
}
