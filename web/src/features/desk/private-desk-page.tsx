import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { clockText, dayIn, later, momentOn } from '../../domain/days.ts';
import { fullName } from '../../domain/names.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { useDeskHead } from '../../parts/desk-tabs.tsx';
import { LongTextField, SelectField, TextField } from '../../parts/form.tsx';
import { can, useMe } from '../../parts/me.ts';
import { NotLiveYet } from '../../parts/not-live.tsx';
import { OwnStudio, type Studio } from '../../parts/own-studios.tsx';
import { Shown } from '../../parts/shown.tsx';
import { useOfficeOptions, useStaff } from '../../parts/staff.ts';
import { usePlatform } from '../../platform/platform.ts';
import { Tick } from '../../ui/field.tsx';
import { Item, List, Note, Page, Row, Section } from '../../ui/page.tsx';
import { Hours } from './hours.tsx';
import { PrivateFor } from '../../parts/private-fields.tsx';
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
    <Page title={texts.private} head={useDeskHead()}>
      <NotLiveYet />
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
              <Hours studio={studio} />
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
              needs={() => ['day', 'time']}
              read={(typed) => ({
                ...read(typed),
                starts_at: momentOn(zone, {
                  day: typed.text('day'),
                  time: typed.text('time'),
                }),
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
  const me = useMe();
  const { request } = open;
  const inText = (moment: string) => clockText(studio.time_zone, moment, language);
  const instructor = nameOfStaff(request.instructor_id);
  // Someone else may have a time, so only the desk says no for everyone.
  const canDecline = worksDesk || (me != null && request.instructor_id === me.person_id);
  return (
    <Item
      actions={
        <>
          <Offer studio={studio} open={open} worksDesk={worksDesk} />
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
      <WhereItStands request={request} inText={inText} withName={nameOfStaff} />
    </Item>
  );
}

/** Whose turn it is. One that ran out can still be answered for a while. */
function WhereItStands({
  request,
  inText,
  withName,
}: {
  request: Schemas['RequestInfo'];
  inText: (moment: string) => string;
  withName: (id: string) => string | undefined;
}) {
  const texts = useMessages().deskPage;
  const { state, offer } = request;
  const by = inText(request.expires_at);
  if (state !== 'offered' || offer == null) {
    return <Note>{state === 'expired' ? texts.ranOut(by) : texts.answerBy(by)}</Note>;
  }
  const instructor = offer.instructor_id == null ? undefined : withName(offer.instructor_id);
  return (
    <>
      <Note>
        {texts.offered(inText(offer.when.starts_at))}{' '}
        {instructor !== undefined && texts.withName(instructor)}
      </Note>
      <Note>{texts.offeredUntil(by)}</Note>
    </>
  );
}

function Offer({ studio, open, worksDesk }: AtDesk & { open: OpenRequest }) {
  const texts = useMessages().deskPage;
  const { request } = open;
  const label = request.state === 'offered' ? texts.offerAgain : texts.offer;
  return (
    <OpenForm label={label} said={`${label}: ${fullName(open)}`} title={fullName(open)}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/appointments/requests/answer"
          submit={texts.send}
          needs={(typed) => (typed.maybe('wished') === null ? ['day', 'time'] : [])}
          marks={{ 'answer.starts_at': ['wished', 'day'] }}
          read={(typed) => ({
            studio_id: studio.studio_id,
            request_id: request.request_id,
            answer: {
              type: 'offer',
              starts_at:
                typed.maybe('wished') ??
                momentOn(studio.time_zone, {
                  day: typed.text('day'),
                  time: typed.text('time'),
                }),
              instructor_id: typed.text('answer.instructor_id'),
            },
            note: typed.text('note'),
          })}
          onDone={close}
          more={cancel}
        >
          <OfferFields studio={studio} request={request} worksDesk={worksDesk} />
          <LongTextField name="note" label={texts.note} />
        </ActForm>
      )}
    </OpenForm>
  );
}

function OfferFields({ studio, request, worksDesk }: AtDesk & { request: Schemas['RequestInfo'] }) {
  const texts = useMessages().deskPage;
  const { now } = usePlatform();
  const language = useLanguage();
  const me = useMe();
  const { staff } = useStaff(studio.studio_id);
  const { options } = useOfficeOptions();
  const zone = studio.time_zone;
  const option = options.find(
    ({ appointment_option_id }) => appointment_option_id === request.appointment_option_id,
  );
  // Whoever does not work the desk offers only their own time.
  const able = staff
    .filter(({ person_id }) => worksDesk || person_id === me?.person_id)
    .filter((one) => option?.option.staff.some(({ person_id }) => person_id === one.person_id));
  const times = request.times.filter((time) => new Date(time) > now());
  const [wished, setWished] = useState(times[0] ?? '');
  return (
    <>
      <SelectField
        key={able.length}
        name="answer.instructor_id"
        label={texts.instructor}
        value={request.instructor_id ?? able[0]?.person_id}
        choices={able.map((one) => [one.person_id, fullName(one)])}
      />
      {times.length > 0 && (
        <SelectField
          name="wished"
          label={texts.time}
          value={wished}
          choices={[
            ...times.map((time) => [time, clockText(zone, time, language)] as const),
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
