import type { ReactNode } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useAct, useRead } from '../../api/hooks.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { Failed, SelectField, TextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Opens } from '../../ui/look.tsx';
import { Thumb, Words } from '../../ui/media.tsx';
import { Button, Item, List, Note, Section } from '../../ui/page.tsx';
import { CopyButton } from '../../parts/copy-button.tsx';
import { type Channel, channelName, useChannels } from './facts.ts';
import { type RowForm, Rows } from './rows.tsx';

type Feed = Schemas['FeedInfo'];
type Choice = Schemas['FeedChoice'];
type Layout = Schemas['FeedLayout'];
const LAYOUTS = ['grid', 'row'] as const satisfies readonly Layout[];

export function FeedsTab() {
  const texts = useMessages().feedsPage;
  const channels = useChannels();
  const forms = useForms();
  return (
    <Section title={texts.title}>
      <Note>{texts.mean}</Note>
      <Note>{texts.fromHere}</Note>
      <Shown reading={useRead('/api/v1/marketing/feeds')}>
        {({ items }) => (
          <Rows
            rows={items}
            idOf={({ feed_id }) => feed_id}
            nameOf={({ name }) => name}
            empty={texts.none}
            forms={() => forms}
          >
            {(feed) => (
              <FeedFacts
                feed={feed}
                channel={channels?.find(({ channel_id }) => channel_id === feed.channel_id)}
              />
            )}
          </Rows>
        )}
      </Shown>
      {channels !== undefined && <MakeFeed channels={channels} />}
    </Section>
  );
}

function MakeFeed({ channels }: { channels: readonly Channel[] }) {
  const texts = useMessages().feedsPage;
  if (channels.length === 0) {
    return <Note>{texts.needsChannel}</Note>;
  }
  return (
    <OpenForm label={texts.make}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/marketing/feeds/create"
          read={(typed) => ({ channel_id: typed.text('channel_id'), ...readFeed(typed) })}
          onDone={close}
          more={cancel}
        >
          <SelectField
            name="channel_id"
            label={texts.channel}
            choices={channels.map((channel) => [channel.channel_id, channelName(channel)])}
          />
          <FeedFields />
        </ActForm>
      )}
    </OpenForm>
  );
}

const readFeed = (typed: Typed) => ({
  name: typed.text('name'),
  hashtag: typed.maybe('hashtag'),
  // What is no such number is refused by name.
  most: Math.min(255, Math.max(0, typed.number('most'))),
  layout: LAYOUTS.find((one) => one === typed.text('layout')) ?? 'grid',
});

function FeedFields({ feed }: { feed?: Feed }) {
  const texts = useMessages().feedsPage;
  return (
    <>
      <TextField name="name" required label={texts.name} hint={texts.nameHint} value={feed?.name} />
      <TextField
        name="most"
        type="number"
        label={texts.most}
        hint={texts.mostHint}
        value={String(feed?.most ?? 9)}
      />
      <TextField
        name="hashtag"
        label={texts.hashtag}
        hint={texts.hashtagHint}
        value={feed?.hashtag ?? undefined}
      />
      <SelectField
        name="layout"
        label={texts.layout}
        value={feed?.layout}
        choices={LAYOUTS.map((one) => [one, texts.layouts[one]])}
      />
    </>
  );
}

function useForms(): readonly RowForm<Feed>[] {
  const messages = useMessages();
  const texts = messages.feedsPage;
  return [
    {
      label: messages.marketingPage.change,
      show: (feed, close, cancel) => <ChangeFeed feed={feed} close={close} cancel={cancel} />,
    },
    {
      label: texts.remove,
      show: ({ feed_id }, close, cancel) => (
        <ActForm
          path="/api/v1/marketing/feeds/remove"
          submit={texts.remove}
          read={() => ({ feed_id })}
          onDone={close}
          more={cancel}
        >
          <p>{texts.removes}</p>
        </ActForm>
      ),
    },
  ];
}

function ChangeFeed({ feed, close, cancel }: { feed: Feed; close: () => void; cancel: ReactNode }) {
  const texts = useMessages().feedsPage;
  return (
    <ActForm
      path="/api/v1/marketing/feeds/change"
      read={(typed) => ({ feed_id: feed.feed_id, version: feed.version, ...readFeed(typed) })}
      onDone={close}
      more={cancel}
    >
      <Note>{texts.follows}</Note>
      <FeedFields feed={feed} />
    </ActForm>
  );
}

function FeedFacts({ feed, channel }: { feed: Feed; channel: Channel | undefined }) {
  const texts = useMessages().feedsPage;
  const facts = [
    channel && channelName(channel),
    texts.atMost(feed.most),
    feed.hashtag && `#${feed.hashtag}`,
    texts.layouts[feed.layout],
  ];
  return (
    <>
      <strong>{feed.name}</strong>
      <Note>{facts.filter(Boolean).join(' · ')}</Note>
      <Opens title={texts.choose}>{() => <Posts feed={feed} />}</Opens>
      <Opens title={texts.putIt}>{() => <Code feed={feed} />}</Opens>
    </>
  );
}

function Code({ feed }: { feed: Feed }) {
  const texts = useMessages().feedsPage;
  const { origin } = usePlatform();
  const code = [
    `<script type="module" src="${origin}/embed/v1.js"></script>`,
    `<openmind-feed feed="${feed.feed_id}">${texts.placeholder}</openmind-feed>`,
  ].join('\n');
  return (
    <>
      <Note>{texts.putItMeans}</Note>
      <Words>{code}</Words>
      <CopyButton text={code} label={texts.copy} said={`${texts.copy}: ${feed.name}`} />
    </>
  );
}

function Posts({ feed }: { feed: Feed }) {
  const texts = useMessages().feedsPage;
  // One for all, so what went wrong is said once.
  const hiding = useAct('/api/v1/marketing/feeds/hide');
  return (
    <>
      <Shown reading={useRead('/api/v1/marketing/feeds/posts', { feed_id: feed.feed_id })}>
        {({ items }) =>
          items.length === 0 ? (
            <p>{texts.noPosts}</p>
          ) : (
            <List>
              {placed(items, feed.most).map(({ choice, state }) => (
                <PostChoice
                  key={choice.post.post_id}
                  choice={choice}
                  state={texts[state]}
                  busy={hiding.busy}
                  onPress={() => {
                    const { post, hidden } = choice;
                    void hiding.act({
                      feed_id: feed.feed_id,
                      post_id: post.post_id,
                      hidden: !hidden,
                    });
                  }}
                />
              ))}
            </List>
          )
        }
      </Shown>
      <Failed failure={hiding.failure} />
    </>
  );
}

/** Which are on the website: the first ones that are not hidden. */
function placed(items: readonly Choice[], most: number) {
  let room = most;
  return items.map((choice) => {
    if (choice.hidden) {
      return { choice, state: 'hidden' as const };
    }
    room -= 1;
    return { choice, state: room >= 0 ? ('shown' as const) : ('waits' as const) };
  });
}

function PostChoice({
  choice: { post, medium, hidden },
  state,
  busy,
  onPress,
}: {
  choice: Choice;
  state: string;
  busy: boolean;
  onPress: () => void;
}) {
  const texts = useMessages().feedsPage;
  const words = post.text.trim().split('\n')[0] ?? '';
  const name = words || texts.noWords;
  const label = hidden ? texts.showAgain : texts.hide;
  return (
    <Item
      actions={
        <Button quiet busy={busy} said={`${label}: ${name}`} onPress={onPress}>
          {label}
        </Button>
      }
    >
      <Thumb medium={medium} />
      {name}
      <Note>{state}</Note>
    </Item>
  );
}
