import type { ReactNode } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useMessages } from '../../i18n/context.ts';
import { OpenForm } from '../../parts/act.tsx';
import { useAsked } from '../../parts/asked.ts';
import { type Choice, Choices, Select } from '../../ui/field.tsx';
import { Button, Note, Row } from '../../ui/page.tsx';
import { Panel } from '../../ui/panel.tsx';
import { choicesOf, lanesOf, peopleOf, projectsOf } from './facts.ts';
import { dueOf, EVERYONE, NO_LANE, NOBODY, pickedOf, toggled } from './picked.ts';
import { type BoardInfo, type BoardPlace, WHENS } from './place.ts';
import { NewTask } from './task-fields.tsx';

/** What each part of the page gets. */
export interface InStudio {
  readonly studioId: string;
  readonly zone: string;
  readonly board: BoardInfo;
  readonly place: BoardPlace;
  /** Who is reading. */
  readonly me: string;
  /** Whose tasks are shown. `null` for everyone's. */
  readonly whose: readonly string[] | null;
  readonly mayApprove: boolean;
  readonly go: (more: BoardPlace) => void;
  readonly openTask: (id: string) => void;
}

/** Everyone's tasks, in all rows and projects, whenever they are due. */
const WHOLE: BoardPlace = {
  who: EVERYONE,
  lane: undefined,
  project: undefined,
  when: undefined,
};

/** Which tasks to show, a way to add one, which begins with what was picked, and what is shown now. */
export function Filters({
  state,
  more,
  ...facts
}: InStudio & {
  state: Schemas['TaskState'];
  /** Another button beside them. */
  more?: ReactNode;
}) {
  const { studioId, board, place, whose } = facts;
  const messages = useMessages();
  const texts = messages.boardPage;
  const { lane, project } = place;
  const isDue = state !== 'backlog';
  const count = [whose ?? undefined, lane, project, isDue ? place.when : undefined].filter(
    (one) => one !== undefined,
  ).length;
  const [person, ...others] = whose ?? [];
  return (
    <>
      <Row>
        <Panel label={texts.filters(count)} close={messages.close}>
          <Picks {...facts} isDue={isDue} />
        </Panel>
        <OpenForm label={texts.addTask} asked={useAsked('add')}>
          {(close, cancel) => (
            <NewTask
              studioId={studioId}
              board={board}
              state={state}
              person={
                person === undefined || person === NOBODY || others.length > 0 ? null : person
              }
              lane={lane === undefined || lane === NO_LANE ? null : lane}
              project={project ?? null}
              onDone={close}
              cancel={cancel}
            />
          )}
        </OpenForm>
        {more}
      </Row>
      <Shows {...facts} place={isDue ? place : { ...place, when: undefined }} isDue={isDue} />
    </>
  );
}

const orNone = (id: string): string | undefined => (id === '' ? undefined : id);

/** What can be picked. It holds at once. */
function Picks({ board, place, whose, go, isDue }: InStudio & { isDue: boolean }) {
  const texts = useMessages().boardPage;
  const lanes: Choice[] = [...lanesOf(board), [NO_LANE, texts.noRow]];
  return (
    <>
      <Choices
        name="who"
        kind="any"
        label={texts.who}
        hint={texts.whoHint}
        chosen={whose ?? []}
        choices={[...peopleOf(board), [NOBODY, texts.nobody]]}
        holds
        onPick={(id) => {
          go({ who: toggled(whose, id) });
        }}
      />
      {isDue && (
        <Choices
          name="when"
          kind="one"
          label={texts.when}
          chosen={[place.when ?? '']}
          choices={[['', texts.always], ...WHENS.map((one) => [one, texts.whens[one]] as const)]}
          holds
          onPick={(picked) => {
            go({ when: WHENS.find((one) => one === picked) });
          }}
        />
      )}
      {board.lanes.length > 0 && (
        <Select
          name="lane"
          label={texts.parts.lane}
          value={place.lane ?? ''}
          choices={choicesOf(lanes, place.lane ?? null, {
            none: texts.allRows,
            gone: texts.gone,
          })}
          holds
          onPick={(id) => {
            go({ lane: orNone(id) });
          }}
        />
      )}
      {board.projects.length > 0 && (
        <Select
          name="project"
          label={texts.parts.project}
          value={place.project ?? ''}
          choices={[['', texts.allProjects], ...projectsOf(board, place.project)]}
          holds
          onPick={(id) => {
            go({ project: orNone(id) });
          }}
        />
      )}
    </>
  );
}

function useShown({ board, place, me, whose }: InStudio): string {
  const texts = useMessages().boardPage;
  const people = [...peopleOf(board), [NOBODY, texts.nobody] as const];
  const nameIn = (all: readonly Choice[], id: string) =>
    all.find(([one]) => one === id)?.[1] ?? texts.gone;
  const { lane, project, when } = place;
  const isOwn = whose?.length === 1 && whose[0] === me;
  const names = (whose ?? []).map((id) => nameIn(people, id)).join(', ');
  return [
    whose === null ? texts.ofEveryone : isOwn ? texts.ofYou : names,
    when === undefined ? '' : texts.whens[when],
    lane === undefined ? '' : lane === NO_LANE ? texts.noRow : nameIn(lanesOf(board), lane),
    project === undefined ? '' : nameIn(projectsOf(board, project), project),
  ]
    .filter((one) => one !== '')
    .join(' · ');
}

/** What is shown now, how much of it presses, and the way back to everything. */
function Shows({ isDue, ...facts }: InStudio & { isDue: boolean }) {
  const texts = useMessages().boardPage;
  const { board, place, whose, me, go } = facts;
  const shown = useShown(facts);
  const own = pickedOf(board.tasks, place, whose).filter(({ state }) => state !== 'backlog');
  const isWhole = whose === null && [place.lane, place.project, place.when].every((one) => !one);
  const isMine = board.tasks.some(({ plan }) => plan.person_id === me);
  return (
    <Row>
      <Note>{shown}</Note>
      {isDue &&
        (['late', 'today'] as const).map((when) => {
          const count = dueOf(own, when, board.today).length;
          const isOn = place.when === when;
          return (
            (count > 0 || isOn) && (
              <Button
                key={when}
                quiet
                on={isOn}
                onPress={() => {
                  go({ when: isOn ? undefined : when });
                }}
              >
                {texts.counts[when](count)}
              </Button>
            )
          );
        })}
      {(!isWhole || isMine) && (
        <Button
          quiet
          onPress={() => {
            go(isWhole ? { who: me } : WHOLE);
          }}
        >
          {isWhole ? texts.onlyYours : texts.showAll}
        </Button>
      )}
    </Row>
  );
}
