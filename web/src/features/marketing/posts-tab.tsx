import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { dayIn, dayText, onClock, timeText, weekOf } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { OpenForm } from '../../parts/act.tsx';
import { can, canFor, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { WeekSteps } from '../../parts/week-of-studio.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Button, Item, List, Note, Section } from '../../ui/page.tsx';
import { type Card, Week } from '../../ui/week.tsx';
import { channelName, type Post, useChannels, useMoment } from './facts.ts';
import { PostDialog } from './post-dialog.tsx';
import { WriteForm } from './write-form.tsx';

type Calendar = Schemas['MarketingCalendar'];
interface WeekFacts {
  readonly days: readonly string[];
  readonly onGo: (day: string | undefined) => void;
}

/** The posts of a week, and those that wait for someone. */
export function PostsTab({ day, onGo }: { day: string | undefined; onGo: WeekFacts['onGo'] }) {
  const { now, timeZone } = usePlatform();
  const days = weekOf(day ?? dayIn(timeZone, now()));
  const week = { first_day: days[0] ?? '', last_day: days[6] ?? '' };
  const reading = useRead('/api/v1/marketing/calendar', week);
  // The buttons stay where they are while another week is read.
  const { outcome } = reading;
  const known = outcome?.type === 'ok' ? outcome.value : undefined;
  return (
    <Posts
      days={days}
      onGo={onGo}
      calendar={known ?? { time_zone: timeZone, plans: [], posts: [] }}
      pending={known === undefined ? <Shown reading={reading}>{() => null}</Shown> : null}
    />
  );
}

/** What waits for someone, in the order of how soon it needs them. */
const WAITING = ['reminded', 'waiting_approval', 'draft'] as const;

function useWaiting() {
  const read = {
    reminded: useRead('/api/v1/marketing/posts', { state: 'reminded' }),
    waiting_approval: useRead('/api/v1/marketing/posts', { state: 'waiting_approval' }),
    draft: useRead('/api/v1/marketing/posts', { state: 'draft' }),
  };
  return WAITING.map((state) => {
    const { outcome } = read[state];
    return { state, posts: outcome?.type === 'ok' ? outcome.value.items : [] };
  });
}

function Posts({
  days,
  onGo,
  calendar,
  pending,
}: WeekFacts & { calendar: Calendar; pending: React.ReactNode }) {
  const { marketingPage: texts, schedulePage: schedule } = useMessages();
  const language = useLanguage();
  const { timeZone } = usePlatform();
  const [opened, setOpened] = useState<string>();
  const channels = useChannels();
  const waiting = useWaiting();
  const toCard = useCard(calendar.time_zone);
  const zone = calendar.time_zone;
  const all = [...calendar.posts, ...waiting.flatMap(({ posts }) => posts)];
  const post = all.find(({ post_id }) => post_id === opened);
  return (
    <>
      {zone !== timeZone && <Note>{schedule.clock(zone)}</Note>}
      <Week
        wide
        title={schedule.weekOf(dayText(days[0] ?? '', language))}
        days={days.map((day) => [day, dayText(day, language)])}
        cards={calendar.posts.flatMap((one) => toCard(one, setOpened))}
        pending={pending}
        empty={texts.nothingDay}
        controls={
          <WeekSteps monday={days[0] ?? ''} onGo={onGo}>
            <Write />
          </WeekSteps>
        }
      />
      {calendar.plans.map(({ plan_id, name }) => (
        <Note key={plan_id}>{texts.plan(name)}</Note>
      ))}
      {waiting.map(({ state, posts }) => (
        <Waiting
          key={state}
          title={texts.states[state]}
          posts={posts}
          zone={zone}
          onOpen={setOpened}
        />
      ))}
      {post !== undefined && (
        <PostDialog
          key={post.post_id}
          post={post}
          channel={channels?.find(({ channel_id }) => channel_id === post.channel_id)}
          zone={zone}
          onClose={() => {
            setOpened(undefined);
          }}
        />
      )}
    </>
  );
}

function Write() {
  const texts = useMessages().marketingPage;
  const me = useMe();
  const channels = useChannels();
  if (channels === undefined || !can(me, 'marketing.edit')) {
    return null;
  }
  const own = channels.filter(({ studio_id }) => canFor(me, 'marketing.edit', studio_id));
  return (
    <OpenForm label={texts.write}>
      {(close, cancel) => <WriteForm channels={own} cancel={cancel} onDone={close} />}
    </OpenForm>
  );
}

const LONGEST = 80;
const shortened = (text: string): string =>
  text.length > LONGEST ? `${text.slice(0, LONGEST).trimEnd()}…` : text;

/** A few words by which people know the post. */
function useWords(): (post: Post) => string {
  const texts = useMessages().marketingPage;
  return ({ body }) => shortened(body.title || body.text || '') || texts.noText;
}

function useNames(): (post: Post) => string {
  const texts = useMessages().marketingPage;
  const channels = useChannels() ?? [];
  return ({ channel_id }) => {
    const channel = channels.find((one) => one.channel_id === channel_id);
    return channel === undefined ? texts.gone : channelName(channel);
  };
}

/** None for a post without a time. */
function useCard(zone: string): (post: Post, onOpen: (id: string) => void) => Card[] {
  const texts = useMessages().marketingPage;
  const language = useLanguage();
  const nameOf = useNames();
  const wordsOf = useWords();
  return (post, onOpen) => {
    if (post.publish_at == null) {
      return [];
    }
    const { day, time } = onClock(zone, post.publish_at);
    const card = {
      id: post.post_id,
      day,
      title: `${timeText(time, language)} ${nameOf(post)}`,
      lines: [texts.states[post.state], wordsOf(post)],
      isOff: false,
      onOpen: () => {
        onOpen(post.post_id);
      },
    };
    return [card];
  };
}

function Waiting({
  title,
  posts,
  zone,
  onOpen,
}: {
  title: string;
  posts: readonly Post[];
  zone: string;
  onOpen: (id: string) => void;
}) {
  const texts = useMessages().marketingPage;
  const nameOf = useNames();
  const wordsOf = useWords();
  const inWords = useMoment(zone);
  if (posts.length === 0) {
    return null;
  }
  return (
    <Section title={title}>
      <List>
        {posts.map((post) => {
          const { problems, publish_at } = post;
          const facts = [
            nameOf(post),
            ...(publish_at == null ? [] : [inWords(publish_at)]),
            ...(problems.length === 0 ? [] : [texts.toFix(problems.length)]),
          ];
          return (
            <Item key={post.post_id}>
              <Button
                quiet
                onPress={() => {
                  onOpen(post.post_id);
                }}
              >
                {wordsOf(post)}
              </Button>
              <Note>{facts.join(' · ')}</Note>
            </Item>
          );
        })}
      </List>
    </Section>
  );
}
