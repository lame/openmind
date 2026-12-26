import { useMessages } from '../../i18n/context.ts';
import { Note } from '../../ui/page.tsx';
import { Filters, type InStudio, picked } from './filters.tsx';
import { TaskList } from './task-list.tsx';

/** What is worth doing, but not planned yet. */
export function Backlog(facts: InStudio) {
  const texts = useMessages().boardPage;
  const tasks = picked(facts.board.tasks, facts.place).filter(({ state }) => state === 'backlog');
  return (
    <>
      <Filters {...facts} state="backlog" />
      {tasks.length === 0 ? <Note>{texts.noBacklog}</Note> : <TaskList {...facts} tasks={tasks} />}
    </>
  );
}
