import { Link } from '@tanstack/react-router';
import type { Outcome, ReadInput, Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { dateText } from '../../domain/days.ts';
import { fullName } from '../../domain/names.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { can, useMe } from '../../parts/me.ts';
import { Face } from '../../parts/face.tsx';
import { usePassText, useWhyNot } from '../../parts/passes.ts';
import { useLast } from '../../parts/find-at-desk.tsx';
import { Shown } from '../../parts/shown.tsx';
import { useAsked } from '../../parts/asked.ts';
import { useTags } from '../../parts/tags.ts';
import { OpenLine } from '../../ui/open-line.tsx';
import { Button, FindRow, List, Note, Page, Row, Tabs } from '../../ui/page.tsx';
import { FindClient } from './find-client.tsx';
import { NewClientFields, readNewClient, useBornLater } from './details.tsx';
import { useState } from 'react';

/** Who to list. The address holds it, so going back from a client shows the same list. */
export interface Filter {
  readonly search?: string | undefined;
  readonly tag?: string | undefined;
  /** Whoever works here, and nobody else. */
  readonly team?: 'only' | undefined;
}

export function ClientsPage({
  filter,
  onSearch,
  onOpen,
}: {
  filter: Filter;
  onSearch: (search: string | undefined) => void;
  onOpen: (personId: string) => void;
}) {
  const texts = useMessages().clientsPage;
  const bornLater = useBornLater();
  const me = useMe();
  const asked = useAsked('add');
  const group = filter.tag ?? filter.team ?? '';
  return (
    <Page title={texts.title} beside={can(me, 'people.edit') && <Seldom />}>
      <FindRow
        more={
          can(me, 'people.edit') && (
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
                  <NewClientFields typed={filter.search} />
                </ActForm>
              )}
            </OpenForm>
          )
        }
      >
        <FindClient search={filter.search} group={group} onSearch={onSearch} />
      </FindRow>
      <Groups filter={filter} />
      <Lines
        key={group}
        asked={{
          search: filter.search ?? null,
          tag_id: filter.tag ?? null,
          staff: filter.team ?? 'without',
          // Whoever works here comes for that, and not with a pass.
          at_a_glance: filter.team === undefined,
        }}
      />
    </Page>
  );
}

/** What is done once in a while. */
function Seldom() {
  const texts = useMessages().clientsPage.seldom;
  return (
    <Row>
      <Link to="/clients/doubles">{texts.doubles}</Link>
      <Link to="/accounts">{texts.accounts}</Link>
      <Link to="/clients/tags">{texts.tags}</Link>
    </Row>
  );
}

/** One press for each. Where there are many tags, they fold into one button. */
function Groups({ filter: { search, tag, team } }: { filter: Filter }) {
  const texts = useMessages().clientsPage;
  const tags = useTags();
  const isPlain = search === undefined && tag === undefined && team === undefined;
  const all: readonly (readonly [name: string, filter: Filter, isOpen: boolean])[] = [
    [texts.title, {}, isPlain],
    [texts.team, { team: 'only' }, team !== undefined],
    ...tags.map(({ tag_id, name }) => [name, { tag: tag_id }, tag === tag_id] as const),
  ];
  const open = all.find(([, , isOpen]) => isOpen);
  return (
    <Tabs label={texts.which} open={open?.[0]}>
      {all.map(([name, to, isOpen], place) => {
        const current = isOpen ? 'page' : undefined;
        return (
          <Link
            key={place}
            to="/clients"
            search={to}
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
  const list = JSON.stringify(asked);
  const [longer, setLonger] = useState<string>();
  const isLonger = longer === list;
  const reading = useRead('/api/v1/people', asked);
  // Until the next list is there, the one before stays, so that nothing jumps while one types.
  const outcome = useLast(reading.outcome);
  return (
    <>
      {asked?.after == null && <HowMany asked={asked} found={outcome} />}
      <Shown reading={{ ...reading, outcome }}>
        {({ items, next }) => (
          <>
            {items.length === 0 && asked?.search == null && <Note>{texts.nobody}</Note>}
            <List>
              {items.map((line) => (
                <Line key={line.person_id} line={line} />
              ))}
            </List>
            {next != null && !isLonger && (
              <Button
                quiet
                onPress={() => {
                  setLonger(list);
                }}
              >
                {texts.more}
              </Button>
            )}
            {next != null && isLonger && <Lines asked={{ ...asked, after: next }} />}
          </>
        )}
      </Shown>
    </>
  );
}

/** Says what a search found, also to who does not see the list change while typing. */
function HowMany({
  asked,
  found,
}: {
  asked: Asked;
  found: Outcome<Schemas['People']> | undefined;
}) {
  const { clientsPage, deskPage } = useMessages();
  const count =
    asked?.search != null && found?.type === 'ok' ? found.value.items.length : undefined;
  return (
    <div role="status">
      {count !== undefined && (
        <Note>{count === 0 ? clientsPage.nobody : deskPage.found(count)}</Note>
      )}
    </div>
  );
}

function Line({ line }: { line: Schemas['PersonLine'] }) {
  const texts = useMessages().clientsPage;
  const tags = useTags();
  const name = fullName(line);
  const reach = line.email ?? line.phone;
  const about = [
    line.archived ? texts.archived : null,
    reach === name ? null : reach,
    ...tags.filter(({ tag_id }) => line.tag_ids.includes(tag_id)).map(({ name }) => name),
  ].filter((fact) => fact != null);
  return (
    <OpenLine
      face={<Face name={line} photo={line.photo} />}
      link={
        <Link to="/clients/$person" params={{ person: line.person_id }}>
          {name}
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
  const whyNot = useWhyNot();
  if (glance == null) {
    return [];
  }
  const [first, ...more] = glance.passes;
  const others = more.length === 0 ? undefined : texts.morePasses(more.length);
  return [
    first === undefined
      ? texts.noPassNow
      : [passText(first), whyNot(first), others].filter(Boolean).join(' · '),
    glance.last_visit == null
      ? texts.noVisit
      : texts.lastVisit(dateText(glance.last_visit, language)),
  ];
}
