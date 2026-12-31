import type { Schemas } from '../../api/client.ts';
import { useAct, useRead } from '../../api/hooks.ts';
import { dateText } from '../../domain/days.ts';
import { lengthText } from '../../domain/hours.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { ActButton, OpenForm } from '../../parts/act.tsx';
import { Failed } from '../../parts/form.tsx';
import { can, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { Select } from '../../ui/field.tsx';
import { Badge, Button, Item, List, Note, Section, Stack } from '../../ui/page.tsx';
import { BoardEmails } from './board-emails.tsx';
import { DayForm } from './day-form.tsx';
import { moveOf, nextOf, peopleOf, stepsIn, useTaskFacts } from './facts.ts';
import type { InStudio } from './filters.tsx';
import { Later } from './later-form.tsx';
import { OwnCalendar } from './own-calendar.tsx';
import { ownWeek, personOf } from './picked.ts';
import type { Task } from './place.ts';
import { Suggested } from './suggested.tsx';
import { TaskList } from './task-list.tsx';

/** How many of the backlog are enough to choose from, for who has room. */
const FEW = 3;

type Weeks = readonly Schemas['PlannedWeek'][];

/** What someone does this week, whether it fits, and what comes next. */
export function ThisWeek(facts: InStudio) {
  const texts = useMessages().boardPage;
  const { studioId, board, place, me, mayApprove, go } = facts;
  const seesAll = can(useMe(), 'team.view', studioId);
  const person = seesAll ? personOf(place, board, me) : me;
  const isOwn = person === me;
  const own = board.tasks.filter(({ plan }) => plan.person_id === person);
  const next = own.filter(({ state }) => state === 'backlog').slice(0, FEW);
  const looks = board.tasks.filter(({ state }) => state === 'in_review');
  return (
    <>
      {seesAll && (
        <Stack>
          <Select
            name="who"
            label={texts.whoseWeek}
            value={person}
            choices={peopleOf(board)}
            holds
            onPick={(who) => {
              go({ who });
            }}
          />
        </Stack>
      )}
      {/* Another person begins anew, without what was ticked for the one before. */}
      <Shown
        key={person}
        reading={useRead('/api/v1/board/week-plan', { studio_id: studioId, person_id: person })}
      >
        {({ weeks, suggestions }) => (
          <>
            <Loads weeks={weeks} />
            {suggestions.length > 0 && <Suggested board={board} suggestions={suggestions} />}
          </>
        )}
      </Shown>
      <Section title={texts.toDoNow}>
        <InOrder {...facts} tasks={ownWeek(own, board.today)} />
      </Section>
      {next.length > 0 && (
        <Section title={texts.nextUp}>
          <Note>{texts.nextUpWhy}</Note>
          <Next {...facts} tasks={next} />
        </Section>
      )}
      {mayApprove && looks.length > 0 && (
        <Section title={texts.whens.look}>
          <TaskList {...facts} tasks={looks} />
        </Section>
      )}
      {isOwn && (
        <>
          <OwnCalendar />
          <BoardEmails />
        </>
      )}
    </>
  );
}

const takenOf = ({ class_minutes, written_minutes, task_minutes }: Weeks[number]): number =>
  class_minutes + written_minutes + task_minutes;

function partsOf(week: Weeks[number], texts: Messages['boardPage']): string {
  const { class_minutes, written_minutes, task_minutes, without_time } = week;
  return [
    class_minutes > 0 && texts.ofClasses(lengthText(class_minutes)),
    written_minutes > 0 && texts.ofCard(lengthText(written_minutes)),
    task_minutes > 0 && texts.ofTasks(lengthText(task_minutes)),
    without_time > 0 && texts.withoutTime(without_time),
  ]
    .filter((one) => one !== false)
    .join(' · ');
}

/** How full each of the next weeks is. */
function Loads({ weeks }: { weeks: Weeks }) {
  const texts = useMessages().boardPage;
  const language = useLanguage();
  const isLimited = weeks.some(({ limit_minutes: limit }) => limit != null);
  return (
    <Section title={texts.nextWeeks}>
      <List>
        {weeks.map((week) => {
          const { monday, limit_minutes: limit } = week;
          const taken = takenOf(week);
          const over = limit == null ? 0 : taken - limit;
          const parts = partsOf(week, texts);
          return (
            <Item key={monday}>
              <strong>{texts.weekFrom(dateText(monday, language))}</strong>
              <p>
                {limit == null
                  ? lengthText(taken)
                  : texts.takenOf(lengthText(taken), lengthText(limit))}{' '}
                {over > 0 && <Badge look="bad">{texts.tooMuch(lengthText(over))}</Badge>}
              </p>
              {parts !== '' && <Note>{parts}</Note>}
            </Item>
          );
        })}
      </List>
      {!isLimited && <Note>{texts.noLimit}</Note>}
    </Section>
  );
}

function Title({ task, board, zone, openTask }: InStudio & { task: Task }) {
  const {
    lines: [, ...lines],
    urgent,
  } = useTaskFacts(board, zone)(task);
  return (
    <>
      <Button
        plain
        onPress={() => {
          openTask(task.task_id);
        }}
      >
        {task.plan.title}
      </Button>
      <Note>{[urgent, ...lines].filter((one) => one !== undefined).join(' · ')}</Note>
    </>
  );
}

/** What is planned, in the order in which the person wants to do it. */
function InOrder({ tasks, ...facts }: InStudio & { tasks: readonly Task[] }) {
  const texts = useMessages().boardPage;
  const { board, mayApprove } = facts;
  const acting = useAct('/api/v1/tasks/move');
  if (tasks.length === 0) {
    return <Note>{texts.freeWeek}</Note>;
  }
  return (
    <>
      <List>
        {tasks.map((task) => {
          const { title } = task.plan;
          const steps = stepsIn(board, tasks, task);
          const next = nextOf(task, mayApprove);
          return (
            <Item
              key={task.task_id}
              actions={
                <>
                  {next !== null && (
                    <ActButton
                      path="/api/v1/tasks/move"
                      input={moveOf(task, { state: next.to })}
                      said={`${texts[next.say]}: ${title}`}
                    >
                      {texts[next.say]}
                    </ActButton>
                  )}
                  {(['up', 'down'] as const).map((way) => {
                    const step = steps[way];
                    return (
                      <Button
                        key={way}
                        quiet
                        busy={acting.busy}
                        off={step === null}
                        said={`${texts[way]}: ${title}`}
                        onPress={() => {
                          if (step !== null) {
                            void acting.act(moveOf(task, step));
                          }
                        }}
                      >
                        {texts[way]}
                      </Button>
                    );
                  })}
                  <OpenForm label={texts.cantFit} said={`${texts.cantFit}: ${title}`}>
                    {(close, cancel) => (
                      <Later board={board} task={task} onDone={close} cancel={cancel} />
                    )}
                  </OpenForm>
                </>
              }
            >
              <Title {...facts} task={task} />
            </Item>
          );
        })}
      </List>
      <Failed failure={acting.failure} />
    </>
  );
}

function Next({ tasks, ...facts }: InStudio & { tasks: readonly Task[] }) {
  const texts = useMessages().boardPage;
  return (
    <List>
      {tasks.map((task) => (
        <Item
          key={task.task_id}
          actions={
            <OpenForm label={texts.planIt} said={`${texts.planIt}: ${task.plan.title}`}>
              {(close, cancel) => (
                <DayForm board={facts.board} task={task} onDone={close} cancel={cancel} />
              )}
            </OpenForm>
          }
        >
          <Title {...facts} task={task} />
        </Item>
      ))}
    </List>
  );
}
