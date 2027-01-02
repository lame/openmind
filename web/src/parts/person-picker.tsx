import { type ReactNode, useState } from 'react';
import type { Schemas } from '../api/client.ts';
import { useRead } from '../api/hooks.ts';
import { fullName } from '../domain/names.ts';
import { typed } from '../domain/typed.ts';
import { useMessages } from '../i18n/context.ts';
import { FormBody, Input } from '../ui/field.tsx';
import { Button, Item, List, Note, Row } from '../ui/page.tsx';
import { WithFace } from './face.tsx';
import { Shown } from './shown.tsx';

type Person = Schemas['PersonLine'];

/** One line to search with. */
export function SearchForm({
  label,
  value,
  onSearch,
}: {
  label: string;
  value?: string | undefined;
  onSearch: (text: string) => void;
}) {
  const texts = useMessages().settingsPage;
  return (
    <form
      role="search"
      onSubmit={(event) => {
        event.preventDefault();
        onSearch(typed(new FormData(event.currentTarget)).text('search'));
      }}
    >
      <FormBody>
        <Input name="search" label={label} value={value} />
      </FormBody>
      <Row>
        <Button quiet>{texts.search}</Button>
      </Row>
    </form>
  );
}

/** Finds one person by name, email or phone. */
export function PersonPicker({
  label,
  onPick,
  ifNobody,
}: {
  label: string;
  onPick: (person: Person) => void;
  /** How to go on when nobody is found. */
  ifNobody?: ReactNode;
}) {
  const [search, setSearch] = useState('');
  return (
    <>
      <SearchForm label={label} onSearch={setSearch} />
      {search !== '' && <Found search={search} onPick={onPick} ifNobody={ifNobody} />}
    </>
  );
}

function Found({
  search,
  onPick,
  ifNobody,
}: {
  search: string;
  onPick: (person: Person) => void;
  ifNobody: ReactNode;
}) {
  const texts = useMessages().settingsPage;
  return (
    <Shown reading={useRead('/api/v1/people', { search, limit: 10 })}>
      {({ items }) =>
        items.length === 0 ? (
          <>
            <Note>{texts.nobody}</Note>
            {ifNobody}
          </>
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
                <WithFace name={person} photo={person.photo}>
                  {fullName(person)}
                  {person.email != null && <Note>{person.email}</Note>}
                </WithFace>
              </Item>
            ))}
          </List>
        )
      }
    </Shown>
  );
}
