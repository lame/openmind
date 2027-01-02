import { Link } from '@tanstack/react-router';
import type { ReadInput, Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { dateText } from '../../domain/days.ts';
import { fullName } from '../../domain/names.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { can, useMe } from '../../parts/me.ts';
import { usePassText } from '../../parts/passes.ts';
import { SearchForm } from '../../parts/person-picker.tsx';
import { Face } from '../../parts/face.tsx';
import { Shown } from '../../parts/shown.tsx';
import { useAsked } from '../../parts/asked.ts';
import { useTags } from '../../parts/tags.ts';
import { OpenLine } from '../../ui/open-line.tsx';
import { Button, List, Note, Page, Row, Stack, Tabs } from '../../ui/page.tsx';
import { NewClientFields, readNewClient, useBornLater } from './details.tsx';
import { useState } from 'react';

/** Who to list. The address holds it, so going back from a client shows the same list. */
export interface Filter {
  readonly search?: string | undefined;
  readonly tag?: string | undefined;
  /** Also whoever works here. A search finds them anyway. */
  readonly team?: 'too' | undefined;
}

const isPlain = ({ search, tag, team }: Filter): boolean =>
  search === undefined && tag === undefined && team === undefined;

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
        <Row>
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
      <Groups filter={filter} />
      <Lines
        key={JSON.stringify(filter)}
        asked={{
          search: filter.search ?? null,
          tag_id: filter.tag ?? null,
          without_staff: isPlain(filter),
          at_a_glance: true,
        }}
      />
    </Page>
  );
}

/** One press for each. Where there are many tags, they fold into one button. */
function Groups({ filter }: { filter: Filter }) {
  const texts = useMessages().clientsPage;
  const tags = useTags();
  const all: readonly (readonly [name: string, filter: Filter, isOpen: boolean])[] = [
    [texts.onlyClients, {}, isPlain(filter)],
    [texts.teamToo, { team: 'too' }, filter.team !== undefined],
    ...tags.map(({ tag_id, name }) => [name, { tag: tag_id }, filter.tag === tag_id] as const),
  ];
  const open = all.find(([, , isOpen]) => isOpen);
  return (
    <Tabs label={texts.which} open={open?.[0]}>
      {all.map(([name, search, isOpen], place) => {
        const current = isOpen ? 'page' : undefined;
        return (
          <Link
            key={place}
            to="/clients"
            search={search}
            // Else the one without anything in its address would be open beside each other one.
            activeOptions={{ exact: true }}
            aria-current={current}
            activeProps={{ 'aria-current': current }}
          >
            {name}
          </Link>
        );
      })}
    </Tabs>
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
  const about = [
    line.archived ? texts.archived : null,
    line.email ?? line.phone,
    ...tags.filter(({ tag_id }) => line.tag_ids.includes(tag_id)).map(({ name }) => name),
  ].filter((fact) => fact != null);
  return (
    <OpenLine
      face={<Face name={line} photo={line.photo} />}
      link={
        <Link to="/clients/$person" params={{ person: line.person_id }}>
          {fullName(line)}
        </Link>
      }
      about={about.join(' · ')}
      facts={useGlance(line.glance)}
    />
  );
}

/** What they come with, and when they last came. */
function useGlance(glance: Schemas['Glance'] | null | undefined): readonly string[] {
  const texts = useMessages().clientsPage;
  const language = useLanguage();
  const passText = usePassText();
  if (glance == null) {
    return [];
  }
  const [first, ...more] = glance.passes;
  const others = more.length === 0 ? [] : [texts.morePasses(more.length)];
  return [
    first === undefined ? texts.noPassNow : [passText(first), ...others].join(' · '),
    glance.last_visit == null
      ? texts.noVisit
      : texts.lastVisit(dateText(glance.last_visit, language)),
  ];
}
