import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { clockText, isDay, timeText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm } from '../../parts/act.tsx';
import { LateAtDesk } from '../../parts/fees.tsx';
import { useOffer } from '../../parts/company.ts';
import { SelectField, TextField } from '../../parts/form.tsx';
import type { Studio } from '../../parts/own-studios.tsx';
import { Shown } from '../../parts/shown.tsx';
import { OldAndNew } from '../../parts/two-steps.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Tick } from '../../ui/field.tsx';
import { Row, Stack } from '../../ui/page.tsx';

type Session = Schemas['OfficeSession'];

interface About {
  readonly studio: Studio;
  readonly session: Session;
  readonly booking: string;
  readonly onDone: () => void;
  /** Goes back to the other things to do. */
  readonly back: ReactNode;
}

/** Takes a client from this class to another one: first the day, then the class. */
export function ChangeClass(about: About) {
  const texts = useMessages().deskPage;
  const { now } = usePlatform();
  const { studio, session, back } = about;
  const { studio_id } = studio;
  const [day, setDay] = useState(session.when.day);
  const reading = useRead('/api/v1/schedule/office', {
    studio_id,
    from: day,
    to: day,
  });
  const fits = (one: Session) =>
    one.session_id !== session.session_id &&
    one.appointment_option_id == null &&
    one.state === 'open' &&
    new Date(one.when.starts_at) > now();
  return (
    <Stack>
      <TextField
        name="day"
        type="date"
        label={texts.day}
        value={day}
        onType={(text) => {
          if (isDay(text)) {
            setDay(text);
          }
        }}
      />
      <Shown reading={reading}>
        {({ items }) => {
          const classes = items.filter(fits);
          return classes.length === 0 ? (
            <>
              <p role="status">{texts.noClass}</p>
              <Row>{back}</Row>
            </>
          ) : (
            <ToClass key={day} {...about} classes={classes} />
          );
        }}
      </Shown>
    </Stack>
  );
}

function ToClass({
  studio,
  session,
  booking,
  onDone,
  back,
  classes,
}: About & { classes: readonly Session[] }) {
  const texts = useMessages().deskPage;
  const language = useLanguage();
  const { nameOf } = useOffer();
  const [picked, setPicked] = useState(classes[0]?.session_id ?? '');
  const next = classes.find(({ session_id }) => session_id === picked);
  const said = ({ service_id, when }: Session) =>
    `${nameOf(service_id)}, ${clockText(studio.time_zone, when.starts_at, language)}`;
  return (
    <ActForm
      path="/api/v1/desk/change"
      submit={texts.change}
      read={(typed) => ({
        studio_id: studio.studio_id,
        booking_id: booking,
        session_id: typed.text('session_id'),
        attendance: null,
        forgive: typed.isOn('forgive'),
      })}
      onDone={onDone}
      more={back}
    >
      <SelectField
        name="session_id"
        label={texts.newClass}
        value={picked}
        onPick={setPicked}
        choices={classes.map((one) => [
          one.session_id,
          [
            `${timeText(one.when.time, language)} ${nameOf(one.service_id)}`,
            texts.booked(one.booked, one.plan.capacity + one.plan.online_capacity),
          ].join(' · '),
        ])}
      />
      <div role="status">
        {next !== undefined && <OldAndNew old={said(session)} next={said(next)} />}
      </div>
      <LateAtDesk studioId={studio.studio_id} booking={booking} />
      <Tick name="forgive" label={texts.changeFree} on={false} />
    </ActForm>
  );
}
