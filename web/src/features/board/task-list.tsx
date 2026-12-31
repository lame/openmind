import { useMessages } from '../../i18n/context.ts';
import { Button, Item, List, Note } from '../../ui/page.tsx';
import { useTaskFacts } from './facts.ts';
import type { InStudio } from './filters.tsx';
import type { Task } from './place.ts';

/** Tasks under each other. */
export function TaskList({ board, zone, openTask, tasks }: InStudio & { tasks: readonly Task[] }) {
  const texts = useMessages().boardPage;
  const factsOf = useTaskFacts(board, zone);
  return (
    <List>
      {tasks.map((task) => {
        const { task_id, plan } = task;
        const { lines, urgent } = factsOf(task);
        return (
          <Item
            key={task_id}
            actions={
              <Button
                quiet
                said={`${texts.open}: ${plan.title}`}
                onPress={() => {
                  openTask(task_id);
                }}
              >
                {texts.open}
              </Button>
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
