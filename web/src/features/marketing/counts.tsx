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
type Texts = Messages['marketingPage'];

interface Counted {
  readonly what: keyof Texts['counted'];
  readonly now: number;
  readonly most: number;
}
/** Something that does not fit, however long it is. */
type Misfit = 'kind_not_possible' | 'text_not_possible' | 'title_not_possible';

const inLetters = (
  what: Counted['what'],
  text: string,
  limit: Limit | null,
  misfit: Misfit,
): (Counted | Misfit)[] => {
  if (limit === null) {
    return text === '' ? [] : [misfit];
  }
  return [{ what, now: lengthOf(text, limit.counting), most: limit.most }];
};

const inTags = (what: Counted['what'], now: number, most: number | null): Counted[] =>
  most === null || now === 0 ? [] : [{ what, now, most }];

function titleLimit(rule: Schemas['TitleRule']): Limit | null {
  if (rule === 'none') {
    return null;
  }
  return 'optional' in rule ? rule.optional : rule.needed;
}

/** What is typed, beside what the network allows, and what it does not take at all. */
export function countsFor({ rules }: Network, said: Typed): readonly (Counted | Misfit)[] {
  const rule = rules.kinds.find(({ kind }) => kind === said.text('kind'));
  if (rule === undefined) {
    return ['kind_not_possible'];
  }
  const text = said.text('body.text');
  const title = said.text('body.title');
  return [
    ...inLetters('text', text, rule.text ?? null, 'text_not_possible'),
    ...(title === ''
      ? []
      : inLetters('title', title, titleLimit(rule.title), 'title_not_possible')),
    ...inTags('hashtags', tagsIn(text, '#'), rules.most_hashtags ?? null),
    ...inTags('mentions', tagsIn(text, '@'), rules.most_mentions ?? null),
  ];
}

/** Counts along while someone types in the form around it. */
export function Counts({ channels, isNew }: { channels: readonly Channel[]; isNew: boolean }) {
  const texts = useMessages().marketingPage;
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
  const picked = isNew ? channels.filter(({ channel_id }) => ids.includes(channel_id)) : channels;
  const counted =
    said === undefined
      ? []
      : networks
          .filter(({ network }) => picked.some((channel) => channel.network === network))
          .map((one) => ({ name: NETWORKS[one.network], counts: countsFor(one, said) }));
  const wrong = counted.filter(({ counts }) => counts.some(isWrong)).map(({ name }) => name);
  return (
    <div ref={place}>
      {counted.map((one) => (
        <CountsOf key={one.name} {...one} />
      ))}
      {/* Read aloud, and only when it changes. The numbers would be with every letter. */}
      <div role="status">
        {wrong.length > 0 && <Count isOver>{texts.doesNotFit(wrong.join(', '))}</Count>}
      </div>
    </div>
  );
}

const isWrong = (one: Counted | Misfit): boolean => typeof one === 'string' || one.now > one.most;

function CountsOf({ name, counts }: { name: string; counts: readonly (Counted | Misfit)[] }) {
  const texts = useMessages().marketingPage;
  const numbers = new Intl.NumberFormat(useLanguage());
  const inWords = (one: Counted | Misfit): string =>
    typeof one === 'string'
      ? texts.problems[one]
      : texts.counted[one.what](numbers.format(one.now), numbers.format(one.most));
  return counts.map((one) => (
    <Count key={typeof one === 'string' ? one : one.what} isOver={isWrong(one)}>
      {name}: {inWords(one)}
    </Count>
  ));
}
