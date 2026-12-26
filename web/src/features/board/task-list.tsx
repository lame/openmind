import { useMessages } from '../../i18n/context.ts';
import { ActButton } from '../../parts/act.tsx';
import { Button, Item, List, Note } from '../../ui/page.tsx';
import { useTaskFacts } from './facts.ts';
import type { InStudio } from './filters.tsx';
import type { Task } from './place.ts';

/** Tasks under each other. One in the backlog can be planned at once. */
export function TaskList({ board, openTask, tasks }: InStudio & { tasks: readonly Task[] }) {
  const texts = useMessages().boardPage;
  const factsOf = useTaskFacts(board);
  return (
    <List>
      {tasks.map((task) => {
        const { task_id, plan, state, version } = task;
        const { lines, urgent } = factsOf(task);
        return (
          <Item
            key={task_id}
            actions={
              <>
                {state === 'backlog' && (
                  <ActButton
                    path="/api/v1/tasks/move"
                    input={{
                      task_id,
                      version,
                      state: 'todo',
                      task_lane_id: plan.task_lane_id,
                      before: null,
                    }}
                    said={`${texts.planIt}: ${plan.title}`}
                  >
                    {texts.planIt}
                  </ActButton>
                )}
                <Button
                  quiet
                  said={`${texts.open}: ${plan.title}`}
                  onPress={() => {
                    openTask(task_id);
                  }}
                >
                  {texts.open}
                </Button>
              </>
            }
          >
            <strong>{plan.title}</strong>
            <Note>{[urgent, ...lines].filter((one) => one !== undefined).join(' · ')}</Note>
          </Item>
        );
      })}
    </List>
  );
}
