import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { dayIn, dayText, later, timeText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { useClock } from '../../parts/clock.ts';
import { useOffer } from '../../parts/company.ts';
import { WithFees } from '../../parts/fees.tsx';
import { useInstructors } from '../../parts/instructors.ts';
import { useLateTexts } from '../../parts/late.ts';
import { usePassText } from '../../parts/passes.ts';
import { Shown } from '../../parts/shown.tsx';
import { OldAndNew, TwoSteps } from '../../parts/two-steps.tsx';
import { WeekSteps } from '../../parts/week-of-studio.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Button, Item, List, Note, Row, Stack } from '../../ui/page.tsx';

type Visit = Schemas['Visit'];
type Target = Schemas['ClassToChangeTo'];
type Answer = Schemas['ClassesToChangeTo'];

interface Chosen {
  readonly target: Target;
  /** What it costs to leave the class before. */
  readonly late: Answer['late'];
}

interface About {
  readonly visit: Visit;
  readonly person: string;
}

/** Takes a booked class to another one that is paid in the same way. */
export function ChangeIt(about: About) {
  const texts = useMessages().bookingPage;
  const { nameOf } = useOffer();
  const { visit } = about;
  const today = useToday(visit);
  const [day, setDay] = useState<string>();
  const first = day ?? today;
  return (
    <OpenForm
      label={texts.change}
      said={`${texts.change}: ${nameOf(visit.service_id)}`}
      title={texts.changeTo}
      isShow
    >
      {(close, cancel) => (
        <TwoSteps<Chosen>
          title={texts.changeTo}
          choose={(onPick) => (
            <Stack>
              <Row>
                <WeekSteps first={first} onGo={setDay}>
                  {null}
                </WeekSteps>
              </Row>
              <Classes visit={visit} first={first} onPick={onPick} />
              <Row>{cancel}</Row>
            </Stack>
          )}
          sure={(chosen, back) => (
            <Sure
              {...about}
              chosen={chosen}
              onDone={close}
              more={
                <>
                  {back}
                  {cancel}
                </>
              }
            />
          )}
        />
      )}
    </OpenForm>
  );
}

function useToday({ time_zone }: Visit): string {
  const { now } = usePlatform();
  return dayIn(time_zone, now());
}

function Classes({
  visit,
  first,
  onPick,
}: {
  visit: Visit;
  first: string;
  onPick: (chosen: Chosen) => void;
}) {
  const texts = useMessages().bookingPage;
  const language = useLanguage();
  const reading = useRead('/api/v1/bookings/change-to', {
    booking_id: visit.booking_id,
    from: first,
    to: later(first, 6),
  });
  return (
    <Shown reading={reading}>
      {({ items, late }) =>
        items.length === 0 ? (
          <p role="status">{texts.noClasses}</p>
        ) : (
          daysOf(items).map(({ day, own }) => (
            <section key={day} aria-label={dayText(day, language)}>
              <h3>{dayText(day, language)}</h3>
              <List>
                {own.map((target) => (
                  <OneClass
                    key={target.session_id}
                    target={target}
                    zone={visit.time_zone}
                    onPick={() => {
                      onPick({ target, late });
                    }}
                  />
                ))}
              </List>
            </section>
          ))
        )
      }
    </Shown>
  );
}

const daysOf = (items: readonly Target[]) =>
  [...new Set(items.map(({ when }) => when.day))].map((day) => ({
    day,
    own: items.filter(({ when }) => when.day === day),
  }));

function OneClass({ target, zone, onPick }: { target: Target; zone: string; onPick: () => void }) {
  const texts = useMessages().bookingPage;
  const language = useLanguage();
  const { timeIn } = useClock();
  const { nameOf } = useOffer();
  const instructor = useInstructors()(target.instructor_id);
  const { day, time } = target.when;
  const name = nameOf(target.service_id);
  const facts = [
    instructor && texts.withName(instructor),
    target.attendance === 'online' && texts.online,
  ].filter(Boolean);
  return (
    <Item
      actions={
        <Button
          quiet
          said={`${texts.choose}: ${name}, ${dayText(day, language)}, ${timeText(time, language)}`}
          onPress={onPick}
        >
          {texts.choose}
        </Button>
      }
    >
      <strong>
        {timeIn(zone, time)} {name}
      </strong>
      {facts.length > 0 && <Note>{facts.join(' · ')}</Note>}
    </Item>
  );
}

/** What changes, what it costs, and the one button that does it. */
function Sure({
  visit,
  person,
  chosen: { target, late },
  onDone,
  more,
}: About & { chosen: Chosen; onDone: () => void; more: ReactNode }) {
  const texts = useMessages().bookingPage;
  const { nameOf } = useOffer();
  const { momentIn } = useClock();
  const { now } = usePlatform();
  const { costs } = useLateTexts();
  const passText = usePassText();
  const passes = useRead('/api/v1/me/passes', { person_id: person }).outcome;
  const pass =
    passes?.type === 'ok'
      ? passes.value.items.find(({ pass_id }) => pass_id === target.pass_id)
      : undefined;
  const at = (moment: string) => momentIn(visit.time_zone, moment);
  const isFree = now() <= new Date(target.cancel_until);
  const ofPass = pass === undefined ? undefined : pass.left == null;
  const hasNoLimit = target.pass_id == null ? false : ofPass;
  return (
    <WithFees studioId={visit.studio_id} person={person} hasNoLimit={hasNoLimit}>
      {(fees, readYes) => (
        <ActForm
          path="/api/v1/bookings/change"
          submit={texts.change}
          read={(typed) => ({
            booking_id: visit.booking_id,
            session_id: target.session_id,
            attendance: target.attendance,
            agrees_to_fees: readYes(typed),
          })}
          onDone={onDone}
          more={more}
        >
          <OldAndNew
            old={`${nameOf(visit.service_id)}, ${at(visit.when.starts_at)}`}
            next={`${nameOf(target.service_id)}, ${at(target.when.starts_at)}`}
          />
          <p>
            {late == null
              ? texts.changeIsFree(at(visit.cancel_until))
              : costs(late, texts.changeIsLate)}
          </p>
          <p>
            {target.pass_id == null
              ? texts.payAtDesk
              : pass !== undefined &&
                (late == null ? texts.paidWith : texts.usesPass)(passText(pass))}
          </p>
          <Note>{isFree ? texts.newUntil(at(target.cancel_until)) : texts.newNeverFree}</Note>
          {fees}
        </ActForm>
      )}
    </WithFees>
  );
}
