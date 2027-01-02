import { Link } from '@tanstack/react-router';
import type { ReadInput, Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { fullName } from '../../domain/names.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { can, useMe } from '../../parts/me.ts';
import { SearchForm } from '../../parts/person-picker.tsx';
import { Shown } from '../../parts/shown.tsx';
import { useAsked } from '../../parts/asked.ts';
import { useTags } from '../../parts/tags.ts';
import { Select } from '../../ui/field.tsx';
import { Button, Item, List, Note, Page, Row, Stack } from '../../ui/page.tsx';
import { NewClientFields, readNewClient, useBornLater } from './details.tsx';
import { useState } from 'react';

/** Who to list. The address holds it, so going back from a client shows the same list. */
export interface Filter {
  readonly search?: string | undefined;
  readonly tag?: string | undefined;
}

export function ClientsPage({
  filter,
  onFilter,
  onOpen,
}: {
  filter: Filter;
  onFilter: (filter: Filter) => void;
  onOpen: (personId: string) => void;
}) {
  const { clientsPage: texts, joiningPage, accountsPage, settingsPage } = useMessages();
  const bornLater = useBornLater();
  const me = useMe();
  const asked = useAsked('add');
  const isFiltered = filter.search !== undefined || filter.tag !== undefined;
  return (
    <Page title={texts.title}>
      <Stack>
        <SearchForm
          key={filter.search}
          label={texts.search}
          value={filter.search}
          onSearch={(search) => {
            onFilter(search === '' ? {} : { search });
          }}
        />
        <TagFilter filter={filter} onFilter={onFilter} />
        <Row>
          {isFiltered && (
            <Button
              quiet
              onPress={() => {
                onFilter({});
              }}
            >
              {texts.all}
            </Button>
          )}
          {can(me, 'people.edit') && <Link to="/accounts">{accountsPage.title}</Link>}
          {can(me, 'people.edit') && <Link to="/clients/doubles">{joiningPage.doubles}</Link>}
          {can(me, 'people.edit') && <Link to="/clients/tags">{settingsPage.clients}</Link>}
          {can(me, 'people.edit') && (
            <OpenForm label={texts.add} asked={asked}>
              {(_, cancel) => (
                <ActForm
                  path="/api/v1/people/create"
                  read={readNewClient}
                  check={bornLater}
                  onDone={({ person_id }) => {
                    onOpen(person_id);
                  }}
                  more={cancel}
                >
                  <NewClientFields />
                </ActForm>
              )}
            </OpenForm>
          )}
        </Row>
      </Stack>
      <Lines
        key={JSON.stringify(filter)}
        asked={{ search: filter.search ?? null, tag_id: filter.tag ?? null }}
      />
    </Page>
  );
}

function TagFilter({ filter, onFilter }: { filter: Filter; onFilter: (filter: Filter) => void }) {
  const texts = useMessages().clientsPage;
  const tags = useTags();
  return tags.length === 0 ? null : (
    <Select
      key={filter.tag}
      name="tag"
      label={texts.tag}
      value={filter.tag ?? ''}
      choices={[['', texts.anyTag], ...tags.map(({ tag_id, name }) => [tag_id, name] as const)]}
      onPick={(tag) => {
        onFilter(tag === '' ? {} : { tag });
      }}
    />
  );
}

type Asked = ReadInput<'/api/v1/people'>[0];

/** One page of the list, and below it those that were asked for. */
function Lines({ asked }: { asked: Asked }) {
  const texts = useMessages().clientsPage;
  const [isLonger, setIsLonger] = useState(false);
  return (
    <Shown reading={useRead('/api/v1/people', asked)}>
      {({ items, next }) => (
        <>
          {items.length === 0 && asked?.after == null && <Note>{texts.nobody}</Note>}
          <List>
            {items.map((line) => (
              <Line key={line.person_id} line={line} />
            ))}
          </List>
          {next != null && !isLonger && (
            <Button
              quiet
              onPress={() => {
                setIsLonger(true);
              }}
            >
              {texts.more}
            </Button>
          )}
          {next != null && isLonger && <Lines asked={{ ...asked, after: next }} />}
        </>
      )}
    </Shown>
  );
}

function Line({ line }: { line: Schemas['PersonLine'] }) {
  const texts = useMessages().clientsPage;
  const tags = useTags();
  const facts = [
    line.archived ? texts.archived : null,
    line.email ?? line.phone,
    ...tags.filter(({ tag_id }) => line.tag_ids.includes(tag_id)).map(({ name }) => name),
  ].filter((fact) => fact != null);
  return (
    <Item>
      <Link to="/clients/$person" params={{ person: line.person_id }}>
        {fullName(line)}
      </Link>
      {facts.length > 0 && <Note>{facts.join(' · ')}</Note>}
    </Item>
  );
}
