import type { ReactNode } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { dateText, dayText, timeText, weekOf } from '../../domain/days.ts';
import { lengthText } from '../../domain/hours.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { type Asked, useAsked } from '../../parts/asked.ts';
import { LongTextField } from '../../parts/form.tsx';
import { can, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { TimeForm, type TimeLine } from '../../parts/time-form.tsx';
import type { Choice } from '../../ui/field.tsx';
import { Button, Facts, Item, List, Note, Prose, Row, Section, Stack } from '../../ui/page.tsx';
import { Answer } from './answer.tsx';
import { isOver, sumOf, useLimits } from './facts.ts';
import type { Around, Card } from './place.ts';
import { WeekSteps } from './week-steps.tsx';

/** The week of one person: the reader, or someone whose card they look after. */
export function TimeCard({ person, ...around }: Around & { person: string | null }) {
  const asked = {
    studio_id: around.studioId,
    person_id: person,
    day: around.day,
  };
  return (
    <Shown reading={useRead('/api/v1/time-cards/one', asked)}>
      {(card) => <Inside {...around} card={card} />}
    </Shown>
  );
}

function Inside({ card, ...around }: Around & { card: Card }) {
  const texts = useMessages().timePage;
  const me = useMe();
  const isOwn = card.person_id === me?.person_id;
  const mayWrite =
    card.week.state !== 'approved' &&
    (around.leads || (isOwn && can(me, 'tasks.edit', around.studioId)));
  const writing = { studioId: around.studioId, card };
  return (
    <>
      {!isOwn && <p>{texts.cardOf(card.person)}</p>}
      <WeekSteps monday={card.monday} today={card.today} go={around.go} />
      <State card={card} />
      <Written {...writing} mayWrite={mayWrite} />
      <Classes classes={card.classes} />
      <Stack>
        <Sums card={card} />
        {around.leads && <Answer studioId={around.studioId} card={card} />}
      </Stack>
      {mayWrite && card.week.state === 'open' && card.lines.length > 0 && (
        <Send studioId={around.studioId} card={card} />
      )}
      <Earlier weeks={card.earlier} go={around.go} />
    </>
  );
}

/** The weeks before, so that nobody has to look for one that was never sent. */
function Earlier({ weeks, go }: { weeks: Card['earlier']; go: Around['go'] }) {
  const texts = useMessages().timePage;
  const language = useLanguage();
  return weeks.length === 0 ? null : (
    <Section title={texts.earlierWeeks}>
      <List>
        {weeks.map(({ monday, minutes, state }) => {
          const name = texts.week(dateText(monday, language));
          return (
            <Item
              key={monday}
              actions={
                <Button
                  quiet
                  said={`${texts.open}: ${name}`}
                  onPress={() => {
                    go({ day: monday });
                  }}
                >
                  {texts.open}
                </Button>
              }
            >
              {name}
              <Note>
                {lengthText(minutes)} · {texts.states[state]}
              </Note>
            </Item>
          );
        })}
      </List>
    </Section>
  );
}

/** The lines, and what can be added to them. */
function Written({ mayWrite, ...writing }: Writing & { mayWrite: boolean }) {
  const texts = useMessages().timePage;
  const asked = useAsked('add');
  return (
    <>
      {asked.isAsked && writing.card.week.state === 'approved' && (
        <Note urgent>{texts.addNone}</Note>
      )}
      {mayWrite && (
        <Row>
          <Write
            {...writing}
            label={texts.add}
            line={{ day: firstDay(writing.card) }}
            asked={asked}
          />
        </Row>
      )}
      <Lines {...writing} mayWrite={mayWrite} />
      {mayWrite && <Suggestions {...writing} />}
    </>
  );
}

/** Today, or in another week the day that was written last. */
const firstDay = ({ monday, today, lines }: Card): string =>
  weekOf(monday).includes(today) ? today : (lines.at(-1)?.plan.day ?? monday);

function State({ card: { week } }: { card: Card }) {
  const texts = useMessages().timePage;
  const { state, reason, returned_because: because, decided_by: by } = week;
  return (
    <>
      <Note>{state === 'approved' ? texts.approvedBy(by ?? '') : texts.states[state]}</Note>
      {because != null && <Prose>{texts.givenBack(by ?? '', because)}</Prose>}
      {reason != null && <Prose>{texts.because(reason)}</Prose>}
    </>
  );
}

interface Writing {
  readonly studioId: string;
  readonly card: Card;
}

/** With the one that was chosen, also where it is no longer among them. */
function choicesOf({ tasks }: Card, taskId: string | null, title: string | null): Choice[] {
  const isGone = taskId !== null && !tasks.some(({ task_id }) => task_id === taskId);
  return [
    ...tasks.map(({ task_id, title: name }) => [task_id, name] as const),
    ...(isGone ? [[taskId, title ?? ''] as const] : []),
  ];
}

function Write({
  studioId,
  card,
  label,
  said,
  line,
  task = null,
  title = null,
  asked,
}: Writing & {
  label: string;
  said?: string;
  asked?: Asked;
  line: TimeLine;
  task?: string | null;
  title?: string | null;
}) {
  return (
    <OpenForm
      label={label}
      {...(said === undefined ? {} : { said })}
      {...(asked === undefined ? {} : { asked })}
    >
      {(close, cancel) => (
        <TimeForm
          studioId={studioId}
          personId={card.person_id}
          today={card.today}
          line={line}
          taskId={task}
          tasks={choicesOf(card, task, title)}
          onDone={close}
          more={cancel}
        />
      )}
    </OpenForm>
  );
}

function Lines({ mayWrite, ...writing }: Writing & { mayWrite: boolean }) {
  const texts = useMessages().timePage;
  const { lines } = writing.card;
  const days = [...new Set(lines.map(({ plan }) => plan.day))];
  if (lines.length === 0) {
    return <p>{texts.nothing}</p>;
  }
  return days.map((day) => (
    <Day key={day} day={day} lines={lines.filter(({ plan }) => plan.day === day)}>
      {(line) => mayWrite && <LineActions {...writing} line={line} />}
    </Day>
  ));
}

function Day({
  day,
  lines,
  children,
}: {
  day: string;
  lines: Card['lines'];
  children: (line: Card['lines'][number]) => ReactNode;
}) {
  const texts = useMessages().timePage;
  const language = useLanguage();
  return (
    <Section
      title={`${dayText(day, language)} · ${lengthText(sumOf(lines.map((one) => one.plan)))}`}
    >
      <List>
        {lines.map((line) => (
          <Item key={line.time_line_id} actions={children(line)}>
            {line.task ?? line.plan.note} · {lengthText(line.plan.minutes)}
            {line.task != null && line.plan.note !== '' && <Prose>{line.plan.note}</Prose>}
            {line.written_by != null && <Note>{texts.writtenBy(line.written_by)}</Note>}
          </Item>
        ))}
      </List>
    </Section>
  );
}

function LineActions({ line, ...writing }: Writing & { line: Card['lines'][number] }) {
  const texts = useMessages().timePage;
  const { time_line_id: id, plan, task } = line;
  const name = task ?? plan.note;
  return (
    <>
      <Write
        {...writing}
        label={texts.change}
        said={texts.changeOne(name)}
        line={{ id, day: plan.day, minutes: plan.minutes, note: plan.note }}
        task={plan.task_id}
        title={task ?? null}
      />
      <ActButton
        path="/api/v1/time-cards/lines/remove"
        input={{ time_line_id: id }}
        said={texts.removeOne(name)}
      >
        {texts.remove}
      </ActButton>
    </>
  );
}

/** What was finished that week and has no time yet. */
function Suggestions(writing: Writing) {
  const texts = useMessages().timePage;
  const { suggestions } = writing.card;
  return suggestions.length === 0 ? null : (
    <Section title={texts.suggestions}>
      <List>
        {suggestions.map(({ task_id, title, day, minutes }) => (
          <Item
            key={task_id}
            actions={
              <Write
                {...writing}
                label={texts.addThis}
                said={texts.addOne(title)}
                line={{ day, minutes: minutes ?? null }}
                task={task_id}
              />
            }
          >
            {title}
          </Item>
        ))}
      </List>
    </Section>
  );
}

function Classes({ classes }: { classes: readonly Schemas['ClassGiven'][] }) {
  const texts = useMessages().timePage;
  const language = useLanguage();
  return classes.length === 0 ? null : (
    <Section title={texts.classes}>
      <Note>{texts.classesWhy}</Note>
      <List>
        {classes.map(({ name, day, time, minutes }) => (
          <Item key={`${day} ${time} ${name}`}>
            {name} · {lengthText(minutes)}
            <Note>
              {dayText(day, language)}, {timeText(time, language)}
            </Note>
          </Item>
        ))}
      </List>
    </Section>
  );
}

const lengthOf = ({ lines, classes }: Card): number =>
  sumOf(lines.map(({ plan }) => plan)) + sumOf(classes);

function Sums({ card }: { card: Card }) {
  const texts = useMessages().timePage;
  const limits = useLimits()(card.limits);
  const facts: (readonly [string, string])[] = [
    [texts.total, lengthText(sumOf(card.lines.map(({ plan }) => plan)))],
    ...(card.classes.length === 0
      ? []
      : [[texts.withClasses, lengthText(lengthOf(card))] as const]),
    ...(limits === '' ? [] : [[texts.shouldBe, limits] as const]),
    ...(card.left_minutes === 0 ? [] : [[texts.left, lengthText(card.left_minutes)] as const]),
  ];
  return (
    <Section title={texts.thisWeek}>
      <Facts facts={facts} />
    </Section>
  );
}

function Send({ studioId, card }: { studioId: string; card: Card }) {
  const texts = useMessages().timePage;
  const isLong = isOver(card.limits, lengthOf(card));
  return (
    <ActForm
      // A change of the week makes it another version, which this form then sends.
      key={card.week.version}
      path="/api/v1/time-cards/send"
      version={card.week.version}
      submit={texts.send}
      needs={() => (isLong ? ['reason'] : [])}
      read={(typed, version) => ({
        studio_id: studioId,
        person_id: card.person_id,
        monday: card.monday,
        reason: typed.text('reason'),
        version,
      })}
    >
      {isLong ? (
        <LongTextField name="reason" label={texts.reason} hint={texts.reasonHint} />
      ) : (
        <Note>{texts.sendWhy}</Note>
      )}
    </ActForm>
  );
}
