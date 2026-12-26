import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { clockText, dateText } from '../../domain/days.ts';
import { fullName } from '../../domain/names.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { useOffer } from '../../parts/company.ts';
import { can, useMe } from '../../parts/me.ts';
import { OwnStudio, type Studio } from '../../parts/own-studios.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Item, List, Note, Page, Row, Section, Stack } from '../../ui/page.tsx';
import { AddSession, CancelRun, ChangeRun } from './change-course.tsx';
import { PlanCourse } from './plan-course.tsx';

type Run = Schemas['CourseRunInfo'];

/** Courses and workshops that people join as a whole, for those who plan and sell them. */
export function CoursesPage({
  studio: chosen,
  onStudio,
}: {
  studio: string | undefined;
  onStudio: (studio: string) => void;
}) {
  const texts = useMessages().coursesPage;
  const me = useMe();
  return (
    <Page title={texts.title}>
      <OwnStudio chosen={chosen} onPick={onStudio}>
        {(studio) => (
          <Section key={studio.studio_id} title={studio.name}>
            {can(me, 'schedule.edit', studio.studio_id) && (
              <Row>
                <PlanCourse studio={studio} />
              </Row>
            )}
            <Runs studio={studio} />
          </Section>
        )}
      </OwnStudio>
    </Page>
  );
}

function Runs({ studio }: { studio: Studio }) {
  const texts = useMessages().coursesPage;
  const { studio_id } = studio;
  return (
    <Shown reading={useRead('/api/v1/courses/office', { studio_id })}>
      {({ items }) =>
        items.length === 0 ? (
          <p>{texts.none}</p>
        ) : (
          <List>
            {items.map((run) => (
              <OneRun key={run.course_run_id} studio={studio} run={run} />
            ))}
          </List>
        )
      }
    </Shown>
  );
}

function OneRun({ studio, run }: { studio: Studio; run: Run }) {
  const texts = useMessages().coursesPage;
  const language = useLanguage();
  const me = useMe();
  const { nameOf } = useOffer();
  const { studio_id, time_zone } = studio;
  const held = run.sessions.filter(({ state }) => state !== 'cancelled');
  const [first, last] = [held[0], held.at(-1)];
  const canPlan = can(me, 'schedule.edit', studio_id);
  const isOn = run.state === 'draft' || run.state === 'open';
  const facts = [
    texts.states[run.state],
    texts.sessions(held.length),
    first &&
      last &&
      texts.fromTo(dateText(first.when.day, language), dateText(last.when.day, language)),
    texts.joined(run.joined, run.places),
  ];
  return (
    <Item
      actions={
        <>
          {can(me, 'bookings.edit', studio_id) && <People studio={studio} run={run} />}
          {canPlan && isOn && <Deeds studio={studio} run={run} />}
          {/* The last one may have to be made up for once the course is over. */}
          {canPlan && run.state !== 'cancelled' && <AddSession studio={studio} run={run} />}
        </>
      }
    >
      <strong>{nameOf(run.service_id)}</strong>
      <Note>{facts.filter(Boolean).join(' · ')}</Note>
      {isOn && <Note>{texts.joinUntil(clockText(time_zone, run.join_until, language))}</Note>}
    </Item>
  );
}

function Deeds({ studio, run }: { studio: Studio; run: Run }) {
  const texts = useMessages().coursesPage;
  const { nameOf } = useOffer();
  const { course_run_id } = run;
  return (
    <>
      {run.state === 'draft' && (
        <ActButton
          path="/api/v1/courses/open"
          input={{ studio_id: studio.studio_id, course_run_id }}
          said={`${texts.show}: ${nameOf(run.service_id)}`}
        >
          {texts.show}
        </ActButton>
      )}
      <ChangeRun studio={studio} run={run} />
      <CancelRun studio={studio} run={run} />
    </>
  );
}

function People({ studio, run }: { studio: Studio; run: Run }) {
  const texts = useMessages().coursesPage;
  const { nameOf } = useOffer();
  const name = nameOf(run.service_id);
  return (
    <OpenForm label={texts.people} said={`${texts.people}: ${name}`} title={name} isShow>
      {(_, cancel) => (
        <Stack>
          <PeopleOf studio={studio.studio_id} run={run} />
          <Row>{cancel}</Row>
        </Stack>
      )}
    </OpenForm>
  );
}

function PeopleOf({ studio, run }: { studio: string; run: Run }) {
  const texts = useMessages().coursesPage;
  const about = { studio_id: studio, course_run_id: run.course_run_id };
  return (
    <Shown reading={useRead('/api/v1/courses/people', about)}>
      {({ items }) =>
        items.length === 0 ? (
          <p>{texts.nobody}</p>
        ) : (
          <List>
            {items.map((one) => (
              <Item
                key={`${one.person_id} ${one.order_id ?? ''} ${one.pass_id ?? ''}`}
                actions={!one.left && <TakeOut about={about} person={one} />}
              >
                {fullName(one)}
                {one.left && <Note>{texts.left}</Note>}
              </Item>
            ))}
          </List>
        )
      }
    </Shown>
  );
}

function TakeOut({
  about,
  person,
}: {
  about: { studio_id: string; course_run_id: string };
  person: Schemas['CoursePerson'];
}) {
  const texts = useMessages().coursesPage;
  const name = fullName(person);
  return (
    <OpenForm label={texts.takeOut} said={`${texts.takeOut}: ${name}`} title={name}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/courses/leave"
          submit={texts.takeOut}
          read={() => ({ ...about, person_id: person.person_id })}
          onDone={close}
          more={cancel}
        >
          <p>{texts.takeOutWhy}</p>
        </ActForm>
      )}
    </OpenForm>
  );
}
