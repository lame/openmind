import { momentText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { usePlatform } from '../../platform/platform.ts';
import {
  type By,
  type Clause,
  type Flag,
  type Gradual,
  inUnit,
  isOther,
  progressOf,
  type Serve,
  valuesText,
} from './values.ts';

type Texts = Messages['flagsPage'];
const UNIT_CODES = { minutes: 'minute', hours: 'hour', days: 'day' } as const;

/** What staff call a variation. */
export const nameOf = ({ variations }: Pick<Flag, 'variations'>, key: string): string =>
  choicesOf({ variations }).find(([one]) => one === key)?.[1] ?? key;

export const choicesOf = ({ variations }: Pick<Flag, 'variations'>) =>
  variations.map(({ key, name }) => [key, name || key] as const);

function byText(by: By, texts: Texts): string {
  if (isOther(by)) {
    return texts.together(by.kind, by.attribute ?? 'key');
  }
  return by.kind === 'person' ? texts.eachPerson : '';
}

export function clauseText(clause: Clause, texts: Texts): string {
  const { kind, attribute, is, not } = clause;
  const values = valuesText(clause).join(texts.or);
  const said = texts.proposed.words.is[is].toLowerCase();
  const what = is === 'in_segment' ? kind : `${kind}.${attribute}`;
  const text = `${what} ${said} ${values}`;
  return not ? texts.notSo(text) : text;
}

/**
 * Everything about a setting in words. A gradual change says how far it is `now`. One that is not
 * what is set here says its `steps`: how far it would be means nothing.
 */
export function useWords(flag: Pick<Flag, 'variations'>, says: 'now' | 'steps' = 'now') {
  const texts = useMessages().flagsPage;
  const language = useLanguage();
  const { now } = usePlatform();
  const percent = (bps: number): string =>
    new Intl.NumberFormat(language, { style: 'percent', maximumFractionDigits: 2 }).format(
      bps / 10_000,
    );
  const moment = (at: string): string => momentText(at, language);
  const name = (key: string): string => nameOf(flag, key);
  const stepsText = ({ from, to, steps, held_at }: Gradual): string => {
    const each = steps.map(({ share_bps, minutes }) => {
      const [long, unit] = inUnit(minutes);
      const style = { style: 'unit', unit: UNIT_CODES[unit], unitDisplay: 'long' } as const;
      return texts.stepFor(percent(share_bps), new Intl.NumberFormat(language, style).format(long));
    });
    const held = typeof held_at === 'string' ? ` ${texts.stoodAt(moment(held_at))}` : '';
    return `${texts.stepsFrom(name(from), name(to), each.join(', '))}${held}`;
  };
  const gradualText = (serve: Gradual): string => {
    if (says === 'steps') {
      return stepsText(serve);
    }
    const { share, state, endsAt } = progressOf(serve, now());
    const has = texts.has(percent(share), name(serve.to), name(serve.from));
    const next = {
      waits: texts.waits(name(serve.from), name(serve.to), moment(serve.starts_at)),
      grows: `${has} ${texts.allAt(moment(endsAt))}`,
      held: `${has} ${texts.stands}`,
      over: texts.everyone(name(serve.to)),
    };
    return next[state];
  };
  const serveText = (serve: Serve): string => {
    switch (serve.type) {
      case 'one':
        return name(serve.variation);
      case 'split': {
        const shares = serve.shares.map(
          ({ variation, share_bps }) => `${percent(share_bps)} ${name(variation)}`,
        );
        return `${shares.join(', ')}${byText(serve.by, texts)}`;
      }
      case 'gradual':
        return `${gradualText(serve)}${byText(serve.by, texts)}`;
    }
  };
  return { texts, name, percent, moment, serveText };
}
