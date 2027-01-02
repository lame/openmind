import { Link } from '@tanstack/react-router';
import type { ReactNode } from 'react';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { useCopyLanguages } from '../../parts/copy-fields.tsx';
import { can, useMe } from '../../parts/me.ts';
import { OwnStudio, type Studio } from '../../parts/own-studios.tsx';
import { Shown } from '../../parts/shown.tsx';
import { StartForm } from '../../parts/started.tsx';
import type { Steps } from '../../parts/steps.tsx';
import { List, Note, Onward, Page, Row, Section } from '../../ui/page.tsx';
import { OneEvent } from './one-event.tsx';
import { type Kind, needsOfPlan, PlanFields, readPlan, wholesOf } from './plan-form.tsx';

/** Webinars and meetings, for those who plan them. */
export function OnlinePage({
  studio: chosen,
  onStudio,
}: {
  studio: string | undefined;
  onStudio: (studio: string) => void;
}) {
  const texts = useMessages().onlinePage;
  const me = useMe();
  return (
    <Page title={texts.title}>
      <p>{texts.why}</p>
      <OwnStudio chosen={chosen} onPick={onStudio}>
        {(studio) =>
          can(me, 'schedule.edit', studio.studio_id) && (
            <AtStudio key={studio.studio_id} studio={studio} />
          )
        }
      </OwnStudio>
      <Onward>
        <Link to="/webinars">{texts.toWebinars}</Link>
      </Onward>
    </Page>
  );
}

function AtStudio({ studio }: { studio: Studio }) {
  const texts = useMessages().onlinePage;
  const { studio_id } = studio;
  return (
    <Shown reading={useRead('/api/v1/live/office', { studio_id })}>
      {({ is_set_up, items }) => {
        const isDone = ({ standing }: (typeof items)[number]) =>
          standing === 'over' || standing === 'called_off';
        const toCome = items.filter((one) => !isDone(one)).reverse();
        const past = items.filter(isDone);
        return (
          <>
            {!is_set_up && (
              <p>
                {texts.notSetUp} <Link to="/settings/variables">{texts.toVariables}</Link>
              </p>
            )}
            <Row>
              {is_set_up && <PlanIt studio={studio} kind="meeting" isNow label={texts.meetNow} />}
              <PlanIt studio={studio} kind="webinar" label={texts.planWebinar} />
              <PlanIt studio={studio} kind="meeting" label={texts.planMeeting} />
            </Row>
            <Section title={texts.toCome}>
              {toCome.length === 0 ? <p>{texts.none}</p> : <Note>{texts.linksWhy}</Note>}
              <List>
                {toCome.map((event) => (
                  <OneEvent key={event.live_event_id} studio={studio} event={event} />
                ))}
              </List>
            </Section>
            {past.length > 0 && (
              <Section title={texts.past}>
                <List>
                  {past.map((event) => (
                    <OneEvent key={event.live_event_id} studio={studio} event={event} />
                  ))}
                </List>
              </Section>
            )}
          </>
        );
      }}
    </Shown>
  );
}

function PlanIt({
  label,
  ...asked
}: {
  studio: Studio;
  kind: Kind;
  label: string;
  isNow?: boolean;
}) {
  const texts = useMessages().onlinePage;
  const form = (close: () => void, cancel: ReactNode, steps?: Steps) => (
    <NewPlan {...asked} onDone={close} cancel={cancel} steps={steps} />
  );
  return asked.kind === 'webinar' ? (
    <StartForm
      label={label}
      procedure="webinar"
      about={asked.studio.studio_id}
      titles={texts.webinarSteps}
    >
      {(steps, close, cancel) => form(close, cancel, steps)}
    </StartForm>
  ) : (
    <OpenForm label={label}>{form}</OpenForm>
  );
}

function NewPlan({
  studio,
  kind,
  isNow = false,
  onDone,
  cancel,
  steps,
}: {
  studio: Studio;
  kind: Kind;
  isNow?: boolean;
  onDone: () => void;
  cancel: ReactNode;
  steps: Steps | undefined;
}) {
  const texts = useMessages().onlinePage;
  const about = { studio, kind, languages: useCopyLanguages({}), isNow };
  return (
    <ActForm
      path="/api/v1/live/plan"
      steps={steps}
      submit={isNow ? texts.meetNow : texts.plan}
      needs={needsOfPlan(about)}
      wholes={wholesOf(about)}
      read={(typed) => ({ studio_id: studio.studio_id, kind, plan: readPlan(typed, about) })}
      onDone={onDone}
      more={cancel}
    >
      <PlanFields about={about} />
    </ActForm>
  );
}
