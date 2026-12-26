import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { dateText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { useOffer } from '../../parts/company.ts';
import { useClock } from '../../parts/clock.ts';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Item, List, Note, Section } from '../../ui/page.tsx';

type Course = Schemas['PublicCourse'];

/** Courses to join, studio by studio. Not shown where there is none. */
export function PublicCourses() {
  const { outcome } = useRead('/api/v1/studios');
  const studios = outcome?.type === 'ok' ? outcome.value.items : [];
  return studios.map((studio) => (
    <CoursesOf key={studio.studio_id} studio={studio} isOnly={studios.length === 1} />
  ));
}

function CoursesOf({ studio, isOnly }: { studio: Schemas['StudioInfo']; isOnly: boolean }) {
  const texts = useMessages().coursesPage;
  const { studio_id, name } = studio;
  return (
    <Shown isQuiet reading={useRead('/api/v1/courses', { studio_id })}>
      {({ items, time_zone }) =>
        items.length > 0 && (
          <Section title={isOnly ? texts.title : `${texts.title} · ${name}`}>
            <List>
              {items.map((course) => (
                <OneCourse key={course.course_run_id} course={course} zone={time_zone} />
              ))}
            </List>
            <Note>{texts.toJoin}</Note>
          </Section>
        )
      }
    </Shown>
  );
}

function OneCourse({ course, zone }: { course: Course; zone: string }) {
  const texts = useMessages().coursesPage;
  const { momentIn } = useClock();
  const { nameOf } = useOffer();
  const { now } = usePlatform();
  const isLate = now() >= new Date(course.join_until);
  const places = course.places_left === 0 ? texts.full : texts.canJoin(course.places_left);
  return (
    <Item>
      <strong>{nameOf(course.service_id)}</strong>
      <Days course={course} zone={zone} />
      <Note>
        {isLate
          ? texts.tooLate
          : `${places} · ${texts.joinUntil(momentIn(zone, course.join_until))}`}
      </Note>
      {course.single_visits && <Note>{texts.singleToo}</Note>}
    </Item>
  );
}

function Days({ course, zone }: { course: Course; zone: string }) {
  const texts = useMessages().coursesPage;
  const language = useLanguage();
  const { momentIn } = useClock();
  const held = course.sessions.filter(({ cancelled }) => !cancelled);
  const [first, last] = [held[0], held.at(-1)];
  if (first === undefined || last === undefined) {
    return null;
  }
  const span = texts.fromTo(dateText(first.when.day, language), dateText(last.when.day, language));
  return (
    <>
      <div>{momentIn(zone, first.when.starts_at)}</div>
      {held.length > 1 && (
        <Note>
          {texts.sessions(held.length)} · {span}
        </Note>
      )}
    </>
  );
}
