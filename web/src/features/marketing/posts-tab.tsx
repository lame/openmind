import { Link } from '@tanstack/react-router';
import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useAllPosts } from '../../api/hooks.ts';
import { dayIn, dayText, onClock, timeText, weekOf } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { OpenForm } from '../../parts/act.tsx';
import { useAsked } from '../../parts/asked.ts';
import { Shown } from '../../parts/shown.tsx';
import { WeekSteps } from '../../parts/week-of-studio.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Note, Onward } from '../../ui/page.tsx';
import { type Card, Week } from '../../ui/week.tsx';
import { known, type Post, useCalendar, useThisWeek } from './facts.ts';
import { OpenedPost, PostList, useNames, useWords } from './post-list.tsx';
import { WriteForm } from './write-form.tsx';

type Calendar = Schemas['MarketingCalendar'];
interface WeekFacts {
  readonly days: readonly string[];
  readonly onGo: (day: string | undefined) => void;
}

/** The posts of a week, and those that wait for someone. */
export function PostsTab({ day, onGo }: { day: string | undefined; onGo: WeekFacts['onGo'] }) {
  const { now, timeZone } = usePlatform();
  // It says the clock, also while another week is read.
  const zone = known(useThisWeek())?.time_zone;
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
    failed: useAllPosts({ state: 'failed' }),
    reminded: useAllPosts({ state: 'reminded' }),
    waiting_approval: useAllPosts({ state: 'waiting_approval' }),
    draft: useAllPosts({ state: 'draft' }),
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
  const asked = useAsked('add');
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
          <WeekSteps first={days[0] ?? ''} onGo={onGo}>
            <OpenForm label={texts.write} asked={asked}>
              {(close, cancel) => <WriteForm cancel={cancel} onDone={close} />}
            </OpenForm>
          </WeekSteps>
        }
      />
      {calendar.plans.map(({ plan_id, name }) => (
        <Onward key={plan_id}>
          <Link to="/marketing/plans/$plan" params={{ plan: plan_id }}>
            {texts.plan(name)}
          </Link>
        </Onward>
      ))}
      {zone !== undefined &&
        waiting.map(({ state, reading }) => (
          <PostList
            key={state}
            title={texts.states[state]}
            reading={reading}
            zone={zone}
            onOpen={setOpened}
          />
        ))}
      {opened !== undefined && zone !== undefined && (
        <OpenedPost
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
