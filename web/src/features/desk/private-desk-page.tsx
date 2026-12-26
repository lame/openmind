import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { clockText, dayIn, later, momentOn } from '../../domain/days.ts';
import { fullName } from '../../domain/names.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { LongTextField, SelectField, TextField } from '../../parts/form.tsx';
import { can, useMe } from '../../parts/me.ts';
import { OwnStudio, type Studio } from '../../parts/own-studios.tsx';
import { Shown } from '../../parts/shown.tsx';
import { useOfficeOptions, useStaff } from '../../parts/staff.ts';
import { usePlatform } from '../../platform/platform.ts';
import { Tick } from '../../ui/field.tsx';
import { Item, List, Note, Page, Row, Section } from '../../ui/page.tsx';
import { PrivateFor } from './private-fields.tsx';
import { StandingTimes } from './standing-times.tsx';

type OpenRequest = Schemas['OpenRequest'];

/** What clients ask for, what is booked by hand, and what comes back each week. */
export function PrivateDeskPage({
  studio: chosen,
  onStudio,
}: {
  studio: string | undefined;
  onStudio: (studio: string) => void;
}) {
  const texts = useMessages().deskPage;
  const me = useMe();
  return (
    <Page title={texts.private}>
      <OwnStudio chosen={chosen} onPick={onStudio}>
        {(studio) => {
          const worksDesk = can(me, 'bookings.edit', studio.studio_id);
          return (
            <div key={studio.studio_id}>
              {worksDesk && (
                <Row>
                  <BookOne studio={studio} />
                </Row>
              )}
              <Requests studio={studio} worksDesk={worksDesk} />
              <StandingTimes studio={studio} worksDesk={worksDesk} />
            </div>
          );
        }}
      </OwnStudio>
    </Page>
  );
}

function BookOne({ studio }: { studio: Studio }) {
  const texts = useMessages().deskPage;
  const { now } = usePlatform();
  const zone = studio.time_zone;
  return (
    <OpenForm label={texts.bookPrivate}>
      {(close, cancel) => (
        <PrivateFor studio={studio} cancel={cancel}>
          {({ read, fields, other }) => (
            <ActForm
              path="/api/v1/appointments/book-for-client"
              submit={texts.bookPrivate}
              read={(typed) => ({
                ...read(typed),
                starts_at: momentOn(zone, { day: typed.text('day'), time: typed.text('time') }),
                pass_id: null,
                pays_at_desk: typed.isOn('pays_at_desk'),
              })}
              onDone={close}
              more={other}
            >
              {fields}
              <TextField
                name="day"
                type="date"
                label={texts.day}
                value={later(dayIn(zone, now()), 1)}
              />
              <TextField name="time" type="time" label={texts.time} value="09:00" />
              <Tick name="pays_at_desk" label={texts.paysHere} on={false} />
            </ActForm>
          )}
        </PrivateFor>
      )}
    </OpenForm>
  );
}

interface AtDesk {
  readonly studio: Studio;
  readonly worksDesk: boolean;
}

function Requests({ studio, worksDesk }: AtDesk) {
  const texts = useMessages().deskPage;
  const { studio_id } = studio;
  return (
    <Section title={texts.requests}>
      <Shown reading={useRead('/api/v1/appointments/requests', { studio_id })}>
        {({ items }) =>
          items.length === 0 ? (
            <p>{texts.noRequests}</p>
          ) : (
            <List>
              {items.map((open) => (
                <OneRequest
                  key={open.request.request_id}
                  studio={studio}
                  open={open}
                  worksDesk={worksDesk}
                />
              ))}
            </List>
          )
        }
      </Shown>
    </Section>
  );
}

function OneRequest({ studio, open, worksDesk }: AtDesk & { open: OpenRequest }) {
  const texts = useMessages().deskPage;
  const language = useLanguage();
  const { nameOf } = useOfficeOptions();
  const { nameOf: nameOfStaff } = useStaff(studio.studio_id);
  const { request } = open;
  const inText = (moment: string) => clockText(studio.time_zone, moment, language);
  const instructor = nameOfStaff(request.instructor_id);
  const by = inText(request.expires_at);
  // Someone else may have a time, so only the desk says no for everyone.
  const canDecline = worksDesk || request.instructor_id != null;
  return (
    <Item
      actions={
        <>
          <Offer studio={studio} open={open} />
          {canDecline && <Decline studio={studio} open={open} />}
        </>
      }
    >
      <strong>{fullName(open)}</strong>
      <div>
        {nameOf(request.appointment_option_id)}{' '}
        {instructor === undefined ? texts.anyone : texts.withName(instructor)}
      </div>
      {request.times.length > 0 && (
        <Note>
          {texts.asksFor} {request.times.map(inText).join(' · ')}
        </Note>
      )}
      {request.message !== '' && <Note>“{request.message}”</Note>}
      <Note>{request.state === 'offered' ? texts.offeredUntil(by) : texts.answerBy(by)}</Note>
    </Item>
  );
}

function Offer({ studio, open }: { studio: Studio; open: OpenRequest }) {
  const texts = useMessages().deskPage;
  const { request } = open;
  const label = request.state === 'offered' ? texts.offerAgain : texts.offer;
  return (
    <OpenForm label={label} said={`${label}: ${fullName(open)}`} title={fullName(open)}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/appointments/requests/answer"
          submit={texts.send}
          read={(typed) => ({
            studio_id: studio.studio_id,
            request_id: request.request_id,
            answer: {
              type: 'offer',
              starts_at:
                typed.maybe('wished') ??
                momentOn(studio.time_zone, { day: typed.text('day'), time: typed.text('time') }),
              instructor_id: typed.text('answer.instructor_id'),
            },
            note: typed.text('note'),
          })}
          onDone={close}
          more={cancel}
        >
          <OfferFields studio={studio} request={request} />
          <LongTextField name="note" label={texts.note} />
        </ActForm>
      )}
    </OpenForm>
  );
}

function OfferFields({ studio, request }: { studio: Studio; request: Schemas['RequestInfo'] }) {
  const texts = useMessages().deskPage;
  const { now } = usePlatform();
  const language = useLanguage();
  const { staff } = useStaff(studio.studio_id);
  const { options } = useOfficeOptions();
  const zone = studio.time_zone;
  const option = options.find(
    ({ appointment_option_id }) => appointment_option_id === request.appointment_option_id,
  );
  const able = staff.filter((one) =>
    option?.option.staff.some(({ person_id }) => person_id === one.person_id),
  );
  const [wished, setWished] = useState(request.times[0] ?? '');
  return (
    <>
      <SelectField
        key={able.length}
        name="answer.instructor_id"
        label={texts.instructor}
        value={request.instructor_id ?? able[0]?.person_id}
        choices={able.map((one) => [one.person_id, fullName(one)])}
      />
      {request.times.length > 0 && (
        <SelectField
          name="wished"
          label={texts.time}
          value={wished}
          choices={[
            ...request.times.map((time) => [time, clockText(zone, time, language)] as const),
            ['', texts.anotherTime],
          ]}
          onPick={setWished}
        />
      )}
      {wished === '' && (
        <>
          <TextField
            name="day"
            type="date"
            label={texts.day}
            value={later(dayIn(zone, now()), 1)}
          />
          <TextField name="time" type="time" label={texts.at} value="09:00" />
        </>
      )}
    </>
  );
}

function Decline({ studio, open }: { studio: Studio; open: OpenRequest }) {
  const texts = useMessages().deskPage;
  return (
    <OpenForm
      label={texts.decline}
      said={`${texts.decline}: ${fullName(open)}`}
      title={fullName(open)}
    >
      {(close, cancel) => (
        <ActForm
          path="/api/v1/appointments/requests/answer"
          submit={texts.decline}
          read={(typed) => ({
            studio_id: studio.studio_id,
            request_id: open.request.request_id,
            answer: { type: 'decline' },
            note: typed.text('note'),
          })}
          onDone={close}
          more={cancel}
        >
          <LongTextField name="note" label={texts.note} />
        </ActForm>
      )}
    </OpenForm>
  );
}
