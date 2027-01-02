import type { ReactNode } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { ChoicesField, LongTextField, SelectField, TextField } from '../../parts/form.tsx';
import { can, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Item, List, Note, Row, Section } from '../../ui/page.tsx';
import { LANGUAGES } from './languages.ts';

type Studio = Schemas['StudioPlaces'];
type Location = Schemas['LocationInfo'];
interface Ending {
  readonly onDone: () => void;
  readonly cancel: ReactNode;
}

const STYLES = ['both', 'classes', 'private'] as const;

export function StudioSettings() {
  const texts = useMessages().settingsPage;
  const me = useMe();
  return (
    <Shown reading={useRead('/api/v1/places')}>
      {({ items }) => (
        <>
          {items
            .filter(({ studio }) => can(me, 'offer.edit', studio.studio_id))
            .map((one) => (
              <OneStudio key={one.studio.studio_id} place={one} canRun={can(me, 'company.edit')} />
            ))}
          {can(me, 'company.edit') && (
            <Section title={texts.addStudio}>
              <OpenForm label={texts.addStudio}>
                {(close, cancel) => <NewStudio onDone={close} cancel={cancel} />}
              </OpenForm>
            </Section>
          )}
        </>
      )}
    </Shown>
  );
}

const readStudio = (typed: Typed) => ({
  name: typed.text('name'),
  style: STYLES.find((style) => style === typed.text('style')) ?? 'both',
  time_zone: typed.text('time_zone'),
  language: typed.text('language'),
});

function StudioFields({ now }: { now: ReturnType<typeof readStudio> }) {
  const messages = useMessages();
  const texts = messages.setUpPage;
  return (
    <>
      <TextField name="name" required label={messages.settingsPage.name} value={now.name} />
      <ChoicesField
        name="style"
        kind="one"
        label={texts.style}
        chosen={[now.style]}
        choices={STYLES.map((style) => [style, texts.styles[style]])}
      />
      <TextField
        name="time_zone"
        required
        label={texts.timeZone}
        value={now.time_zone}
        suggestions={Intl.supportedValuesOf('timeZone')}
      />
      <SelectField
        name="language"
        label={texts.language}
        value={now.language}
        choices={LANGUAGES(now.language)}
      />
    </>
  );
}

function NewStudio({ onDone, cancel }: Ending) {
  const { timeZone } = usePlatform();
  return (
    <ActForm path="/api/v1/studios/create" read={readStudio} onDone={onDone} more={cancel}>
      <StudioFields now={{ name: '', style: 'both', time_zone: timeZone, language: 'en' }} />
    </ActForm>
  );
}

function OneStudio({ place, canRun }: { place: Studio; canRun: boolean }) {
  const texts = useMessages().settingsPage;
  const { studio, state } = place;
  const { studio_id } = studio;
  return (
    <Section title={studio.name}>
      <Row>
        <span>{texts.states[state]}</span>
        {canRun && (
          <>
            <OpenForm label={texts.change} title={studio.name}>
              {(close, cancel) => (
                <ActForm
                  path="/api/v1/studios/change"
                  version={place.version}
                  read={(typed, opened) => ({
                    studio_id,
                    version: opened,
                    ...readStudio(typed),
                  })}
                  onDone={close}
                  more={cancel}
                >
                  <StudioFields now={studio} />
                </ActForm>
              )}
            </OpenForm>
            {state === 'open' ? (
              <ActButton path="/api/v1/studios/close" input={{ studio_id }}>
                {texts.closeStudio}
              </ActButton>
            ) : (
              <ActButton path="/api/v1/studios/open" input={{ studio_id }}>
                {texts.openStudio}
              </ActButton>
            )}
          </>
        )}
      </Row>
      <Locations place={place} />
      <Rooms place={place} />
    </Section>
  );
}

const readLocation = (typed: Typed) => ({
  name: typed.text('name'),
  address: {
    lines: typed
      .text('address.lines')
      .split('\n')
      .map((line) => line.trim())
      .filter((line) => line !== ''),
    city: typed.text('address.city'),
    region: typed.text('address.region'),
    postal_code: typed.text('address.postal_code'),
    country: typed.text('address.country').toUpperCase(),
  },
});

function LocationFields({ now }: { now?: Location }) {
  const texts = useMessages().settingsPage;
  const address = now?.address;
  return (
    <>
      <TextField name="name" required label={texts.name} value={now?.name} />
      <LongTextField
        name="address.lines"
        required
        label={texts.street}
        value={address?.lines.join('\n')}
      />
      <TextField name="address.city" required label={texts.city} value={address?.city} />
      <TextField name="address.region" label={texts.region} value={address?.region} />
      <TextField name="address.postal_code" label={texts.postalCode} value={address?.postal_code} />
      <TextField
        name="address.country"
        required
        label={texts.country}
        value={address?.country ?? 'US'}
      />
    </>
  );
}

export function Locations({ place }: { place: Studio }) {
  const messages = useMessages();
  const texts = messages.settingsPage;
  const { studio_id, locations } = place.studio;
  return (
    <>
      <h3>{texts.addresses}</h3>
      <List>
        {locations.map((one) => (
          <Item
            key={one.location_id}
            actions={
              <>
                <OpenForm label={texts.change} title={one.name}>
                  {(close, cancel) => (
                    <ActForm
                      path="/api/v1/locations/change"
                      version={one.version}
                      read={(typed, opened) => ({
                        studio_id,
                        location_id: one.location_id,
                        version: opened,
                        ...readLocation(typed),
                      })}
                      onDone={close}
                      more={cancel}
                    >
                      <LocationFields now={one} />
                    </ActForm>
                  )}
                </OpenForm>
                <ActButton
                  path="/api/v1/locations/archive"
                  input={{ studio_id, location_id: one.location_id }}
                >
                  {messages.remove}
                </ActButton>
              </>
            }
          >
            {one.name}
            <Note>{[...one.address.lines, one.address.city].join(', ')}</Note>
          </Item>
        ))}
      </List>
      <OpenForm label={texts.addAddress}>
        {(close, cancel) => (
          <ActForm
            path="/api/v1/locations/create"
            read={(typed) => ({ studio_id, ...readLocation(typed) })}
            onDone={close}
            more={cancel}
          >
            <LocationFields />
          </ActForm>
        )}
      </OpenForm>
    </>
  );
}

function RoomFields({ now }: { now?: Schemas['RoomInfo'] }) {
  const texts = useMessages().settingsPage;
  return (
    <>
      <TextField name="name" required label={texts.name} value={now?.name} />
      <TextField name="capacity" type="number" label={texts.fits} value={now?.capacity ?? 10} />
    </>
  );
}

const readRoom = (typed: Typed) => ({
  name: typed.text('name'),
  capacity: typed.number('capacity'),
});

export function Rooms({ place }: { place: Studio }) {
  const messages = useMessages();
  const texts = messages.settingsPage;
  const { studio_id, locations } = place.studio;
  const [first] = locations;
  return (
    <>
      <h3>{texts.rooms}</h3>
      <List>
        {place.rooms.map((one) => (
          <Item
            key={one.room_id}
            actions={
              <>
                <OpenForm label={texts.change} title={one.name}>
                  {(close, cancel) => (
                    <ActForm
                      path="/api/v1/rooms/change"
                      version={one.version}
                      read={(typed, opened) => ({
                        studio_id,
                        room_id: one.room_id,
                        version: opened,
                        ...readRoom(typed),
                      })}
                      onDone={close}
                      more={cancel}
                    >
                      <RoomFields now={one} />
                    </ActForm>
                  )}
                </OpenForm>
                <ActButton path="/api/v1/rooms/archive" input={{ studio_id, room_id: one.room_id }}>
                  {messages.remove}
                </ActButton>
              </>
            }
          >
            {one.name}
            <Note>{texts.people(one.capacity)}</Note>
          </Item>
        ))}
      </List>
      {first === undefined ? (
        <Note>{texts.noAddress}</Note>
      ) : (
        <OpenForm label={texts.addRoom}>
          {(close, cancel) => (
            <ActForm
              path="/api/v1/rooms/create"
              read={(typed) => ({
                studio_id,
                location_id: typed.maybe('location_id') ?? first.location_id,
                ...readRoom(typed),
              })}
              onDone={close}
              more={cancel}
            >
              {locations.length > 1 && (
                <SelectField
                  name="location_id"
                  label={texts.addresses}
                  value={first.location_id}
                  choices={locations.map(({ location_id, name }) => [location_id, name])}
                />
              )}
              <RoomFields />
            </ActForm>
          )}
        </OpenForm>
      )}
    </>
  );
}
