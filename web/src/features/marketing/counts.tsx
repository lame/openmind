import { useEffect, useRef, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { lengthOf, tagsIn } from '../../domain/letters.ts';
import { type Typed, typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { NETWORKS } from '../../i18n/texts/marketing.ts';
import { Count } from '../../ui/field.tsx';
import type { Channel } from './facts.ts';

type Network = Schemas['NetworkInfo'];
type Limit = Schemas['TextLimit'];

interface Counted {
  readonly what: keyof Messages['marketingPage']['counted'];
  readonly now: number;
  readonly most: number;
}

const inLetters = (what: Counted['what'], text: string, limit: Limit | null): Counted[] =>
  limit === null ? [] : [{ what, now: lengthOf(text, limit.counting), most: limit.most }];

const inTags = (what: Counted['what'], now: number, most: number | null): Counted[] =>
  most === null || now === 0 ? [] : [{ what, now, most }];

function titleLimit(rule: Schemas['TitleRule']): Limit | null {
  if (rule === 'none') {
    return null;
  }
  return 'optional' in rule ? rule.optional : rule.needed;
}

/** What is typed, beside what the network allows. `null` where it does not take such a post. */
export function countsFor({ rules }: Network, said: Typed): readonly Counted[] | null {
  const rule = rules.kinds.find(({ kind }) => kind === said.text('kind'));
  if (rule === undefined) {
    return null;
  }
  const text = said.text('body.text');
  const title = said.text('body.title');
  return [
    ...inLetters('text', text, rule.text ?? null),
    ...(title === '' ? [] : inLetters('title', title, titleLimit(rule.title))),
    ...inTags('hashtags', tagsIn(text, '#'), rules.most_hashtags ?? null),
    ...inTags('mentions', tagsIn(text, '@'), rules.most_mentions ?? null),
  ];
}

/** Counts along while someone types in the form around it. */
export function Counts({ channels }: { channels: readonly Channel[] }) {
  const place = useRef<HTMLDivElement>(null);
  const [said, setSaid] = useState<Typed>();
  const { outcome } = useRead('/api/v1/marketing/networks');
  useEffect(() => {
    const form = place.current?.closest('form');
    const read = () => {
      setSaid(form ? typed(new FormData(form)) : undefined);
    };
    read();
    form?.addEventListener('input', read);
    return () => form?.removeEventListener('input', read);
  }, []);
  const networks = outcome?.type === 'ok' ? outcome.value.items : [];
  const ids = said?.all('channel_ids') ?? [];
  // A post that is there already has one channel, and no boxes to tick.
  const picked = channels.filter(
    ({ channel_id }) => channels.length === 1 || ids.includes(channel_id),
  );
  return (
    <div ref={place}>
      {said !== undefined &&
        networks
          .filter(({ network }) => picked.some((channel) => channel.network === network))
          .map((network) => <CountsOf key={network.network} network={network} said={said} />)}
    </div>
  );
}

function CountsOf({ network, said }: { network: Network; said: Typed }) {
  const texts = useMessages().marketingPage;
  const numbers = new Intl.NumberFormat(useLanguage());
  const name = NETWORKS[network.network];
  const counts = countsFor(network, said);
  if (counts === null) {
    return (
      <Count isOver>
        {name}: {texts.problems.kind_not_possible}
      </Count>
    );
  }
  return counts.map(({ what, now, most }) => (
    <Count key={what} isOver={now > most}>
      {name}: {texts.counted[what](numbers.format(now), numbers.format(most))}
    </Count>
  ));
}
