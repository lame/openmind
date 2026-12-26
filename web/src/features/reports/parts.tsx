import { Link } from '@tanstack/react-router';
import { csvOf } from '../../domain/csv.ts';
import { dateText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { usePlatform } from '../../platform/platform.ts';
import { Below, Figure, Figures } from '../../ui/figures.tsx';
import { Button, Note } from '../../ui/page.tsx';
import { type Around, fileName, type Shown } from './facts.ts';
import { type Behind, type Days, tidy, type View } from './place.ts';

/** Each number with what it counts, what it was before, and the way to the people behind it. */
export function Numbers({ numbers, around }: { numbers: readonly Shown[]; around: Around }) {
  const texts = useMessages().reportsPage;
  return (
    <Figures>
      {numbers.map(({ name, now, before, who }) => (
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

export function useSpan() {
  const texts = useMessages().reportsPage;
  const language = useLanguage();
  return ({ from, until }: Days): string =>
    texts.span(dateText(from, language), dateText(until, language));
}

/** Which days these are, and which they are held against. */
export function Compared({ days, before }: { days: Days; before: Days }) {
  const texts = useMessages().reportsPage;
  const language = useLanguage();
  const span = useSpan();
  return (
    <>
      <h2>{span(days)}</h2>
      <Note>
        {texts.comparedWith(dateText(before.from, language), dateText(before.until, language))}
      </Note>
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
