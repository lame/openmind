import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useAct, useRead } from '../../api/hooks.ts';
import { timeText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { NETWORKS } from '../../i18n/texts/marketing.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { ChoicesField, Failed, SelectField, TextField } from '../../parts/form.tsx';
import { canFor, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import type { Choice } from '../../ui/field.tsx';
import { Button, Item, List, Note, Section } from '../../ui/page.tsx';
import { type Channel, channelName } from './facts.ts';

type Time = Schemas['PostingTime'];
const DAYS = [
  'monday',
  'tuesday',
  'wednesday',
  'thursday',
  'friday',
  'saturday',
  'sunday',
] as const satisfies readonly Time['weekday'][];

const isNetwork = (name: string): name is Schemas['Network'] => Object.hasOwn(NETWORKS, name);
const NAMES = Object.keys(NETWORKS).filter(isNetwork);

export function ChannelsTab() {
  const texts = useMessages().marketingPage;
  return (
    <Section title={texts.channels}>
      <Note>{texts.byHand}</Note>
      <Shown reading={useRead('/api/v1/marketing/channels')}>
        {({ items }) => (
          <>
            {items.length === 0 && <p>{texts.noChannelsYet}</p>}
            <List>
              {items.map((channel) => (
                <OneChannel key={channel.channel_id} channel={channel} />
              ))}
            </List>
          </>
        )}
      </Shown>
      <AddChannel />
    </Section>
  );
}

/** For whom this person may add a channel: the whole company, or their studios. */
function useOwners(): readonly Choice[] {
  const texts = useMessages().marketingPage;
  const me = useMe();
  const { outcome } = useRead('/api/v1/places');
  const places = outcome?.type === 'ok' ? outcome.value.items : [];
  const studios = places
    .filter(({ studio, state }) => state !== 'closed' && mayEdit(studio.studio_id))
    .map(({ studio }) => [studio.studio_id, studio.name] as const);
  function mayEdit(studio: string | null) {
    return canFor(me, 'marketing.edit', studio);
  }
  return [...(mayEdit(null) ? [['', texts.wholeCompany] as const] : []), ...studios];
}

function AddChannel() {
  const texts = useMessages().marketingPage;
  const owners = useOwners();
  if (owners.length === 0) {
    return null;
  }
  return (
    <OpenForm label={texts.addChannel}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/marketing/channels/create"
          read={(typed) => ({
            network: NAMES.find((one) => one === typed.text('network')) ?? 'instagram',
            name: typed.text('name'),
            link: typed.maybe('link'),
            studio_id: typed.maybe('studio_id'),
          })}
          onDone={close}
          more={cancel}
        >
          <SelectField
            name="network"
            label={texts.network}
            choices={NAMES.map((name) => [name, NETWORKS[name]])}
          />
          <NameFields />
          <SelectField name="studio_id" label={texts.speaksFor} choices={owners} />
        </ActForm>
      )}
    </OpenForm>
  );
}

function NameFields({ channel }: { channel?: Channel }) {
  const texts = useMessages().marketingPage;
  return (
    <>
      <TextField name="name" label={texts.name} value={channel?.name} />
      <TextField
        name="link"
        label={texts.page}
        hint={texts.pageHint}
        value={channel?.link ?? undefined}
      />
    </>
  );
}

function OneChannel({ channel }: { channel: Channel }) {
  const texts = useMessages().marketingPage;
  const canEdit = canFor(useMe(), 'marketing.edit', channel.studio_id);
  const { channel_id } = channel;
  const actions: ReactNode = canEdit && (
    <>
      <OpenForm label={texts.change} title={channelName(channel)}>
        {(close, cancel) => <ChangeChannel channel={channel} close={close} cancel={cancel} />}
      </OpenForm>
      <OpenForm label={texts.addTimes}>
        {(close, cancel) => <AddTimes channel={channel} close={close} cancel={cancel} />}
      </OpenForm>
      <OpenForm label={texts.removeChannel} title={channelName(channel)}>
        {(close, cancel) => (
          <ActForm
            path="/api/v1/marketing/channels/archive"
            submit={texts.removeChannel}
            read={() => ({ channel_id })}
            onDone={close}
            more={cancel}
          >
            <p>{texts.removesChannel}</p>
          </ActForm>
        )}
      </OpenForm>
    </>
  );
  return (
    <Item actions={actions}>
      <strong>{channelName(channel)}</strong>
      <Times channel={channel} canEdit={canEdit} />
    </Item>
  );
}

interface FormFacts {
  readonly channel: Channel;
  readonly close: () => void;
  readonly cancel: ReactNode;
}

function ChangeChannel({ channel: given, close, cancel }: FormFacts) {
  // What a colleague saves meanwhile must not pass for something this person saw.
  const [channel] = useState(given);
  return (
    <ActForm
      path="/api/v1/marketing/channels/change"
      read={(typed) => ({
        channel_id: channel.channel_id,
        name: typed.text('name'),
        link: typed.maybe('link'),
        version: channel.version,
      })}
      onDone={close}
      more={cancel}
    >
      <NameFields channel={channel} />
    </ActForm>
  );
}

const isSame = (one: Time, other: Time): boolean =>
  one.weekday === other.weekday && one.time === other.time;

function Times({ channel, canEdit }: { channel: Channel; canEdit: boolean }) {
  const messages = useMessages();
  const texts = messages.marketingPage;
  const language = useLanguage();
  const { channel_id } = channel;
  // What was last sent counts until the channel is read again, which may fail.
  const [left, setLeft] = useState<{ after: Channel; times: readonly Time[]; version: number }>();
  const { times, version } =
    left?.after === channel ? left : { times: channel.posting_times, version: channel.version };
  // One for all, as each sends every time that stays.
  const removing = useAct('/api/v1/marketing/channels/set-posting-times');
  const leave = async (others: readonly Time[]) => {
    const outcome = await removing.act({ channel_id, posting_times: others, version });
    if (outcome.type === 'ok') {
      setLeft({ after: channel, times: others, version: version + 1 });
    }
  };
  if (times.length === 0) {
    return (
      <Note>
        {texts.times}: {texts.noTimes}
      </Note>
    );
  }
  return (
    <>
      <Note>
        {texts.times} · {messages.schedulePage.clock(channel.time_zone)}
      </Note>
      <ul>
        {times.map((one) => {
          const day = messages.schedulePage.weekdays[one.weekday];
          const text = `${day}, ${timeText(one.time, language)}`;
          const others = times.filter((other) => !isSame(one, other));
          return (
            <li key={text}>
              {text}{' '}
              {canEdit && (
                <Button
                  quiet
                  busy={removing.busy}
                  said={texts.removeTime(text)}
                  onPress={() => void leave(others)}
                >
                  {messages.remove}
                </Button>
              )}
            </li>
          );
        })}
      </ul>
      <Failed failure={removing.failure} />
    </>
  );
}

function AddTimes({ channel: given, close, cancel }: FormFacts) {
  // As in `ChangeChannel`.
  const [channel] = useState(given);
  const messages = useMessages();
  const texts = messages.marketingPage;
  const { channel_id, posting_times: times, version } = channel;
  return (
    <ActForm
      path="/api/v1/marketing/channels/set-posting-times"
      read={(typed) => {
        const time = typed.text('time');
        const days = typed.all('posting_times');
        const added = DAYS.filter((day) => days.length === 0 || days.includes(day)).map(
          (weekday) => ({
            weekday,
            time,
          }),
        );
        const known = times.filter((one) => !added.some((other) => isSame(one, other)));
        return { channel_id, posting_times: [...known, ...added], version };
      }}
      onDone={close}
      more={cancel}
    >
      <ChoicesField
        kind="any"
        name="posting_times"
        label={texts.days}
        hint={texts.daysHint}
        chosen={[]}
        choices={DAYS.map((day) => [day, messages.schedulePage.weekdays[day]])}
      />
      <TextField name="time" type="time" label={texts.time} value="09:00" />
    </ActForm>
  );
}
