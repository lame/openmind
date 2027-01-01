import { Link } from '@tanstack/react-router';
import { type ReactNode, useEffect, useRef } from 'react';
import { csvOf } from '../../domain/csv.ts';
import { dateText, momentText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { usePlatform } from '../../platform/platform.ts';
import { Below, Figure, Figures } from '../../ui/figures.tsx';
import { Button, List, Note } from '../../ui/page.tsx';
import { type Around, fileName, type Shown } from './facts.ts';
import { type Behind, type Days, reportOf, tidy, type View } from './place.ts';

/** Each number with what it counts, what it was before, and the way to the people behind it. */
export function Numbers({ numbers, around }: { numbers: readonly Shown[]; around: Around }) {
  const texts = useMessages().reportsPage;
  return (
    <Figures>
      {numbers.map(({ name, now, before, who, orders }) => (
        <Figure
          key={name}
          name={texts.names[name]}
          value={now}
          before={before === undefined ? undefined : texts.before(before)}
          why={texts.why[name]}
        >
          {who !== undefined && around.seesNames && (
            <Link to="/reports" search={tidy({ ...around.place, who })}>
              {texts.who[who]}
            </Link>
          )}
          {orders !== undefined && (
            <Link to="/reports" search={tidy({ ...around.place, orders })}>
              {texts.orders[orders]}
            </Link>
          )}
        </Figure>
      ))}
    </Figures>
  );
}

/** A number in a table that leads to its people. */
export function ToPeople({
  around,
  who,
  of,
  name,
  children,
}: {
  around: Around;
  who: Behind;
  of: { readonly service: string } | { readonly instructor: string };
  /** Of the service or the instructor. */
  name: string;
  children: string;
}) {
  const texts = useMessages().reportsPage;
  return around.seesNames ? (
    <Link
      to="/reports"
      search={tidy({ ...around.place, who, ...of })}
      aria-label={`${children}. ${texts.moreOf(texts.who[who], name)}`}
    >
      {children}
    </Link>
  ) : (
    children
  );
}

/** What stands above a list behind a number, with the way back. */
export function ListHead({
  around,
  title,
  children,
}: {
  around: Around;
  title: string;
  children?: ReactNode;
}) {
  const texts = useMessages().reportsPage;
  const span = useSpan();
  const heading = useRef<HTMLHeadingElement>(null);
  // The link that led here is gone, and with it the place of the keyboard.
  useEffect(() => {
    heading.current?.focus();
  }, []);
  return (
    <>
      <Link to="/reports" search={reportOf(around.place)}>
        {texts.back}
      </Link>
      <h2 ref={heading} tabIndex={-1}>
        {title}
      </h2>
      <Note>{span(around.days)}</Note>
      {children}
    </>
  );
}

/** One page of a list. When it was asked for, the keyboard goes on with its first line, because the
 * button that asked is gone. */
export function OnePage({ isNext, children }: { isNext: boolean; children: ReactNode }) {
  const list = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (isNext) {
      list.current?.querySelector('a')?.focus();
    }
  }, [isNext]);
  return (
    <div ref={list}>
      <List>{children}</List>
    </div>
  );
}

export function useSpan() {
  const texts = useMessages().reportsPage;
  const language = useLanguage();
  return ({ from, until }: Days): string =>
    texts.span(dateText(from, language), dateText(until, language));
}

/** Numbers that are older than this say so. */
const OLD = 60_000;

/** Says so when what is shown is not of this moment. */
export function CountedUntil({ moment }: { moment: string }) {
  const texts = useMessages().reportsPage;
  const language = useLanguage();
  const { now } = usePlatform();
  const age = now().getTime() - new Date(moment).getTime();
  return age > OLD && <Note>{texts.countedUntil(momentText(moment, language))}</Note>;
}

/** Which days these are, which they are held against, and until when it was counted. */
export function Compared({
  days,
  before,
}: {
  days: Days & { readonly counted_until: string };
  before: Days;
}) {
  const texts = useMessages().reportsPage;
  const language = useLanguage();
  const span = useSpan();
  return (
    <>
      <h2>{span(days)}</h2>
      <Note>
        {texts.comparedWith(dateText(before.from, language), dateText(before.until, language))}
      </Note>
      <CountedUntil moment={days.counted_until} />
    </>
  );
}

/** All that is on the screen, as a file. Numbers in it are plain, so that programs can read them. */
export function Download({
  view,
  days,
  rows,
}: {
  view: View;
  days: Days;
  rows: () => readonly (readonly (string | number | null | undefined)[])[];
}) {
  const texts = useMessages().reportsPage;
  const { saveText } = usePlatform();
  return (
    <Below>
      <Button
        onPress={() => {
          const written = rows().map((row) => row.map((cell) => String(cell ?? '')));
          saveText(csvOf(written), fileName(texts.fileNames, view, days));
        }}
      >
        {texts.download}
      </Button>
    </Below>
  );
}
