import { useState } from 'react';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { Shown } from '../../parts/shown.tsx';
import { Button, Note, Row } from '../../ui/page.tsx';
import type { InStudio } from './filters.tsx';
import { TaskList } from './task-list.tsx';

/** Everything that was finished or given up, the newest first. */
export function ClosedTasks(facts: InStudio) {
  const messages = useMessages();
  const texts = messages.boardPage;
  const [after, setAfter] = useState<string | null>(null);
  const reading = useRead('/api/v1/tasks/closed', {
    studio_id: facts.studioId,
    ...(after !== null && { after }),
  });
  return (
    <Shown reading={reading}>
      {({ items, next }) => (
        <>
          {items.length === 0 ? (
            <Note>{texts.noClosed}</Note>
          ) : (
            <TaskList {...facts} tasks={items} />
          )}
          <Row>
            {after !== null && (
              <Button
                quiet
                onPress={() => {
                  setAfter(null);
                }}
              >
                {messages.salesPage.newest}
              </Button>
            )}
            {next != null && (
              <Button
                quiet
                onPress={() => {
                  setAfter(next);
                }}
              >
                {messages.salesPage.older}
              </Button>
            )}
          </Row>
        </>
      )}
    </Shown>
  );
}
