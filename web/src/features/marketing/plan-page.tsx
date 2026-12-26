import { Link } from '@tanstack/react-router';
import type { Schemas } from '../../api/client.ts';
import { useAllPosts, useRead } from '../../api/hooks.ts';
import { dateText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { Shown } from '../../parts/shown.tsx';
import { Note, Section } from '../../ui/page.tsx';
import { Table } from '../../ui/table.tsx';
import { known, type Post, useThisWeek } from './facts.ts';
import { PlanLinks, usePlaceName } from './plan-links.tsx';
import { OpenedPost, PostList } from './post-list.tsx';
import { useState } from 'react';

type Plan = Schemas['MarketingPlanInfo'];
type Counts = Schemas['ResultCounts'];

/** What a plan has going on, and what came of it. */
export function PlanPage({ planId }: { planId: string }) {
  const texts = useMessages().marketingPage;
  const plans = useRead('/api/v1/marketing/plans');
  return (
    <>
      <p>
        <Link to="/marketing/plans">{texts.allPlans}</Link>
      </p>
      <Shown reading={plans}>
        {({ items }) => {
          const plan = items.find(({ plan_id }) => plan_id === planId);
          return plan === undefined ? <p>{texts.planGone}</p> : <PlanDetails plan={plan} />;
        }}
      </Shown>
    </>
  );
}

function PlanDetails({ plan }: { plan: Plan }) {
  const texts = useMessages().marketingPage;
  const language = useLanguage();
  const { plan_id, name, first_day, last_day, goal } = plan;
  const reading = useRead('/api/v1/marketing/plans/result', { plan_id });
  return (
    <>
      <Section title={name}>
        <Note>{texts.fromTo(dateText(first_day, language), dateText(last_day, language))}</Note>
        <Shown reading={reading}>
          {({ all, by_source }) => (
            <>
              {goal != null && <TowardsGoal goal={goal} counts={all} />}
              <Results all={all} bySource={by_source} />
            </>
          )}
        </Shown>
      </Section>
      <PlanLinks planId={plan_id} />
      <PlanPosts planId={plan_id} />
    </>
  );
}

function TowardsGoal({ goal, counts }: { goal: Schemas['PlanGoal']; counts: Counts }) {
  const texts = useMessages().marketingPage;
  const language = useLanguage();
  const { measure, target } = goal;
  const now = counts[measure];
  const said = texts.ofGoal(
    now.toLocaleString(language),
    target.toLocaleString(language),
    texts.measures[measure],
  );
  return (
    <p>
      <strong>{said}</strong>{' '}
      <progress value={Math.min(now, target)} max={target} aria-label={said} />
    </p>
  );
}

const MEASURES = ['visits', 'sign_ups', 'bookings'] as const;

function Results({ all, bySource }: { all: Counts; bySource: readonly Schemas['SourceResult'][] }) {
  const texts = useMessages().marketingPage;
  const language = useLanguage();
  const placeName = usePlaceName();
  if (bySource.length === 0) {
    return <p>{texts.noResult}</p>;
  }
  const row = (id: string, name: string, counts: Counts) => ({
    id,
    cells: [name, ...MEASURES.map((one) => counts[one].toLocaleString(language))],
  });
  return (
    <>
      <Table
        heads={[texts.stands, ...MEASURES.map((one) => texts.measures[one])]}
        rows={[
          ...bySource.map(({ source, medium, counts }) =>
            row(`${source}/${medium}`, placeName(source, medium), counts),
          ),
          row('all', texts.together, all),
        ]}
      />
      <Note>{texts.resultMeans}</Note>
    </>
  );
}

function PlanPosts({ planId }: { planId: string }) {
  const texts = useMessages().marketingPage;
  const reading = useAllPosts({ plan_id: planId });
  const [opened, setOpened] = useState<Post>();
  return (
    <Shown reading={useThisWeek()}>
      {({ time_zone: zone }) => (
        <>
          <PostList
            title={texts.calendar}
            reading={reading}
            zone={zone}
            onOpen={setOpened}
            withState
          />
          {opened !== undefined && (
            <OpenedPost
              key={opened.post_id}
              seen={opened}
              all={known(reading) ?? []}
              zone={zone}
              onClose={() => {
                setOpened(undefined);
              }}
            />
          )}
        </>
      )}
    </Shown>
  );
}
