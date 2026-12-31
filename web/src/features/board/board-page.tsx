import { useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useRead } from '../../api/hooks.ts';
import type { Schemas } from '../../api/client.ts';
import { useMessages } from '../../i18n/context.ts';
import { can, canFor, useMe } from '../../parts/me.ts';
import { OpenStudio } from '../../parts/own-studios.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Page, Tabs } from '../../ui/page.tsx';
import { Backlog } from './backlog.tsx';
import { ClosedTasks } from './closed-tasks.tsx';
import { Columns } from './columns.tsx';
import type { InStudio } from './filters.tsx';
import { Lists } from './lists.tsx';
import { type BoardPlace, tidy, type View, VIEWS } from './place.ts';
import { hasOwn, whoseOf } from './picked.ts';
import { Projects } from './projects.tsx';
import { TaskDialog } from './task-dialog.tsx';
import { Timeline } from './timeline.tsx';
import { ThisWeek } from './week.tsx';

/** What there is to do in a studio, and how far it is. */
export function BoardPage({
  place,
  onGo,
}: {
  place: BoardPlace;
  onGo: (place: BoardPlace) => void;
}) {
  const texts = useMessages().boardPage;
  return (
    <Page title={texts.title} wide>
      <OpenStudio
        chosen={place.studio}
        may={['tasks.edit']}
        onPick={(studio) => {
          onGo(tidy({ studio, view: place.view }));
        }}
      >
        {(studio) => <OfStudio key={studio.studio_id} studio={studio} place={place} onGo={onGo} />}
      </OpenStudio>
    </Page>
  );
}

function OfStudio({
  studio: { studio_id, time_zone },
  place,
  onGo,
}: {
  studio: Schemas['StudioInfo'];
  place: BoardPlace;
  onGo: (place: BoardPlace) => void;
}) {
  const texts = useMessages().boardPage;
  const me = useMe();
  const { view = 'board' } = place;
  const mayApprove = can(me, 'tasks.approve', studio_id);
  const mayArrange = canFor(me, 'tasks.approve', null);
  const shown = VIEWS.filter((one) => one !== 'lists' || mayArrange);
  const go = (more: BoardPlace) => {
    onGo(tidy({ ...place, studio: studio_id, ...more }));
  };
  return (
    <>
      <Tabs label={texts.title}>
        {shown.map((one: View) => (
          <Link
            key={one}
            to="/board"
            search={tidy({
              ...place,
              studio: studio_id,
              view: one,
              task: undefined,
            })}
            aria-current={one === view ? 'page' : undefined}
            activeProps={{ 'aria-current': one === view ? 'page' : undefined }}
          >
            {texts.views[one]}
          </Link>
        ))}
      </Tabs>
      <Shown reading={useRead('/api/v1/board', { studio_id })}>
        {(board) => (
          <OfBoard
            studioId={studio_id}
            zone={time_zone}
            board={board}
            place={place}
            me={me?.person_id ?? ''}
            mayApprove={mayApprove}
            mayArrange={mayArrange}
            go={go}
          />
        )}
      </Shown>
    </>
  );
}

function OfBoard({
  mayArrange,
  ...known
}: Omit<InStudio, 'whose' | 'openTask'> & { mayArrange: boolean }) {
  const { board, place, me, go } = known;
  // As it was when the page opened. It must not turn to other tasks while someone works with it.
  const [beginsWithOwn] = useState(() => hasOwn(board, me));
  const { view = 'board', task } = place;
  const facts = {
    ...known,
    whose: whoseOf(place, me, beginsWithOwn),
    openTask: (id: string) => {
      go({ task: id });
    },
  };
  return (
    <>
      {(view !== 'lists' || mayArrange) && <OneView {...facts} view={view} />}
      {task !== undefined && (
        <TaskDialog
          key={task}
          {...facts}
          taskId={task}
          onClose={() => {
            go({ task: undefined });
          }}
        />
      )}
    </>
  );
}

function OneView({ view, ...facts }: InStudio & { view: View }) {
  switch (view) {
    case 'board':
      return <Columns {...facts} />;
    case 'week':
      return <ThisWeek {...facts} />;
    case 'backlog':
      return <Backlog {...facts} />;
    case 'projects':
      return <Projects {...facts} />;
    case 'timeline':
      return <Timeline {...facts} />;
    case 'closed':
      return <ClosedTasks {...facts} />;
    case 'lists':
      return <Lists board={facts.board} />;
  }
}
