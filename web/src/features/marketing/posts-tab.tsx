import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { type Reading, useAllPosts, useRead } from '../../api/hooks.ts';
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

const useCalendar = (days: readonly string[]) =>
  useRead('/api/v1/marketing/calendar', { first_day: days[0] ?? '', last_day: days[6] ?? '' });

const known = <T,>({ outcome }: Reading<T>): T | undefined =>
  outcome?.type === 'ok' ? outcome.value : undefined;

/** The posts of a week, and those that wait for someone. */
export function PostsTab({ day, onGo }: { day: string | undefined; onGo: WeekFacts['onGo'] }) {
  const { now, timeZone } = usePlatform();
  // The week of today says which clock the company has, also while another week is read.
  const zone = known(useCalendar(weekOf(dayIn(timeZone, now()))))?.time_zone;
  const days = weekOf(day ?? dayIn(zone ?? timeZone, now()));
  const reading = useCalendar(days);
  // The buttons stay where they are while another week is read.
  const calendar = known(reading);
  return (
    <Posts
      days={days}
      onGo={onGo}
      zone={calendar?.time_zone ?? zone}
      calendar={calendar ?? { plans: [], posts: [] }}
      pending={calendar === undefined ? <Shown reading={reading}>{() => null}</Shown> : null}
    />
  );
}

/** What waits for someone, in the order of how soon it needs them. */
const WAITING = ['failed', 'reminded', 'waiting_approval', 'draft'] as const;

function useWaiting() {
  const read = {
    failed: useAllPosts('failed'),
    reminded: useAllPosts('reminded'),
    waiting_approval: useAllPosts('waiting_approval'),
    draft: useAllPosts('draft'),
  };
  return WAITING.map((state) => ({ state, reading: read[state] }));
}

function Posts({
  days,
  onGo,
  zone,
  calendar,
  pending,
}: WeekFacts & {
  /** The clock of the company, once it is known. No time is shown or asked for before. */
  zone: string | undefined;
  calendar: Pick<Calendar, 'plans' | 'posts'>;
  pending: React.ReactNode;
}) {
  const { marketingPage: texts, schedulePage: schedule } = useMessages();
  const language = useLanguage();
  const { timeZone } = usePlatform();
  const [opened, setOpened] = useState<Post>();
  const waiting = useWaiting();
  const toCard = useCard(zone);
  const all = [...calendar.posts, ...waiting.flatMap(({ reading }) => known(reading) ?? [])];
  return (
    <>
      {zone !== undefined && zone !== timeZone && <Note>{schedule.clock(zone)}</Note>}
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
      {zone !== undefined &&
        waiting.map(({ state, reading }) => (
          <Waiting
            key={state}
            title={texts.states[state]}
            reading={reading}
            zone={zone}
            onOpen={setOpened}
          />
        ))}
      {opened !== undefined && zone !== undefined && (
        <Opened
          key={opened.post_id}
          seen={opened}
          all={all}
          zone={zone}
          onClose={() => {
            setOpened(undefined);
          }}
        />
      )}
    </>
  );
}

/** It stays open with what was typed, also when a colleague moved the post out of every list here. */
function Opened({
  seen,
  all,
  zone,
  onClose,
}: {
  /** The post as it was when it was opened. */
  seen: Post;
  all: readonly Post[];
  zone: string;
  onClose: () => void;
}) {
  const channels = useChannels();
  const latest = all.find(({ post_id }) => post_id === seen.post_id);
  const post = latest ?? seen;
  if (channels === undefined) {
    return null;
  }
  return (
    <PostDialog
      post={post}
      isGone={latest === undefined}
      channel={channels.find(({ channel_id }) => channel_id === post.channel_id)}
      zone={zone}
      onClose={onClose}
    />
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
  const channels = useChannels();
  return ({ channel_id }) => {
    if (channels === undefined) {
      return '';
    }
    const channel = channels.find((one) => one.channel_id === channel_id);
    return channel === undefined ? texts.gone : channelName(channel);
  };
}

/** None for a post without a time. */
function useCard(zone: string | undefined): (post: Post, onOpen: (post: Post) => void) => Card[] {
  const texts = useMessages().marketingPage;
  const language = useLanguage();
  const nameOf = useNames();
  const wordsOf = useWords();
  return (post, onOpen) => {
    if (post.publish_at == null || zone === undefined) {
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
        onOpen(post);
      },
    };
    return [card];
  };
}

function Waiting({
  title,
  reading,
  zone,
  onOpen,
}: {
  title: string;
  reading: Reading<readonly Post[]>;
  zone: string;
  onOpen: (post: Post) => void;
}) {
  const texts = useMessages().marketingPage;
  const nameOf = useNames();
  const wordsOf = useWords();
  const inWords = useMoment(zone);
  const { outcome } = reading;
  if (outcome === undefined) {
    return null;
  }
  if (outcome.type !== 'ok') {
    return (
      <Section title={title}>
        <Shown reading={reading}>{() => null}</Shown>
      </Section>
    );
  }
  const posts = outcome.value;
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
                  onOpen(post);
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
