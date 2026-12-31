import type { Cents } from '../../domain/cents.ts';
import { dateText } from '../../domain/days.ts';
import { hoursText } from '../../domain/hours.ts';
import { moneyText } from '../../domain/money.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { Line, Terms } from './place.ts';

const joined = (facts: readonly string[]): string =>
  facts.filter((fact) => fact !== '').join(' · ');

const percent = (bps: number, language: string): string =>
  new Intl.NumberFormat(language, { style: 'percent', maximumFractionDigits: 2 }).format(
    bps / 10_000,
  );

/** Such as "$50.00", in the currency of the studio. */
export function useMoney(currency: string): (amount: Cents) => string {
  const language = useLanguage();
  return (amount) => moneyText(amount, currency, language);
}

type Of<Type extends Terms['type']> = Extract<Terms, { type: Type }>;

/** What was agreed, in words. */
export function useTermsText(currency: string): (terms: Terms) => string {
  const page = useMessages().staffPayPage;
  const texts = page.terms;
  const language = useLanguage();
  const money = useMoney(currency);
  /** Nothing where it would only say zero. */
  const some = (amount: Cents, say: (price: string) => string): string =>
    amount === 0 ? '' : say(money(amount));
  const missed = (who: Of<'per_session'>['who']): string =>
    who === 'had_a_place' ? texts.missedToo : '';
  const session = ({ base, bonus, who }: Of<'per_session'>) => [
    texts.session(money(base)),
    bonus === null ? '' : texts.bonus(money(bonus.each), bonus.above),
    missed(who),
  ];
  const person = ({ each, least, most, who }: Of<'per_person'>) => [
    texts.person(money(each)),
    some(least, texts.least),
    most === null ? '' : texts.most(money(most)),
    missed(who),
  ];
  const share = (terms: Of<'share'>) => [
    texts.share(percent(terms.share, language)),
    terms.fees === 0 ? '' : texts.fees(percent(terms.fees, language)),
    some(terms.costs, texts.costs),
    some(terms.member_visit, texts.member),
    some(terms.least, texts.least),
  ];
  return (terms) => {
    switch (terms.type) {
      case 'per_session':
        return joined(session(terms));
      case 'per_person':
        return joined(person(terms));
      case 'per_taught_hour':
        return joined([texts.taught(money(terms.rate)), missed(terms.who)]);
      case 'share':
        return joined(share(terms));
      case 'hourly':
        return texts.hourly(money(terms.rate));
      case 'salary':
        return texts.salary(money(terms.yearly));
      case 'not_paid_here':
        return page.kinds.not_paid_here;
    }
  };
}

/** What a line is for. Hours and a salary have no name of their own. */
export function useLineName(): (line: Line) => string {
  const texts = useMessages().staffPayPage;
  const language = useLanguage();
  return ({ about, label, day }) => {
    if (about.type === 'hours') {
      return texts.hoursOf(dateText(day, language));
    }
    return about.type === 'salary' ? texts.salaryOf(dateText(day, language)) : label;
  };
}

/** How a line was worked out, so that anyone can do the sum again. */
export function useBasisText(currency: string): (line: Line) => string {
  const { staffPayPage, timePage } = useMessages();
  const texts = staffPayPage.basis;
  const language = useLanguage();
  const money = useMoney(currency);
  const termsText = useTermsText(currency);
  const hours = (minutes: number): string => timePage.hours(hoursText(minutes, language));
  const session = (basis: Extract<Line['basis'], { type: 'session' }>): string => {
    const income = basis.income ?? null;
    return joined([
      termsText(basis.terms),
      texts.people(basis.people),
      texts.minutes(basis.minutes),
      income === null ? '' : texts.income(money(income.brought_in)),
      income === null || income.member_visits === 0 ? '' : texts.members(income.member_visits),
    ]);
  };
  const how = (basis: Line['basis']): string => {
    switch (basis.type) {
      case 'session':
        return session(basis);
      case 'hours':
        return joined(
          basis.parts.map((part) => texts.hours(hours(part.minutes), money(part.rate))),
        );
      case 'salary':
        return joined(basis.parts.map((part) => texts.days(part.days, money(part.yearly))));
      case 'extra':
        return texts.extra;
      case 'gone':
        return texts.gone;
    }
  };
  return ({ basis, paid_before }) =>
    joined([
      how(basis),
      paid_before === 0 || basis.type === 'gone' ? '' : texts.before(money(paid_before)),
    ]);
}
