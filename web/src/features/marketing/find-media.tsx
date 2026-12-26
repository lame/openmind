import { type ReactNode, useState } from 'react';
import { isFound } from '../../domain/find.ts';
import { useMessages } from '../../i18n/context.ts';
import { FormBody, Input } from '../../ui/field.tsx';
import { Note } from '../../ui/page.tsx';
import type { Media } from './facts.ts';

/** With fewer, looking is quicker than typing. */
const FEW = 6;

const HINTED = 15;

/** The tags that are used most, for a hint. */
export function mostUsed(media: readonly Media[]): string[] {
  const uses = new Map<string, number>();
  for (const tag of media.flatMap(({ tags }) => tags)) {
    uses.set(tag, (uses.get(tag) ?? 0) + 1);
  }
  const order = [...uses].toSorted(([one, ones], [other, others]) =>
    ones === others ? one.localeCompare(other) : others - ones,
  );
  return order.slice(0, HINTED).map(([tag]) => tag);
}

/** Every tag that is in use, for suggestions. */
const tagsOf = (media: readonly Media[]): string[] =>
  [...new Set(media.flatMap(({ tags }) => tags))].toSorted((one, other) =>
    one.localeCompare(other),
  );

const says = (typed: string, { title, alt_text, credit, tags }: Media): boolean =>
  isFound(typed, [title, alt_text, credit, ...tags]);

/** A field to find pictures and clips by what is written about them, above those that fit. */
export function FindMedia({
  media,
  isKept = () => false,
  children,
}: {
  media: readonly Media[];
  /** Stays, whatever is typed. */
  isKept?: (medium: Media) => boolean;
  children: (found: readonly Media[]) => ReactNode;
}) {
  const texts = useMessages().marketingPage;
  const [typed, setTyped] = useState('');
  const isShort = media.length <= FEW && typed === '';
  const fitting = new Set(media.filter((medium) => says(typed, medium)));
  const found = media.filter((medium) => isKept(medium) || fitting.has(medium));
  return (
    <>
      {!isShort && (
        <FormBody>
          <Input
            name="find"
            type="search"
            label={texts.find}
            hint={texts.findHint}
            suggestions={tagsOf(media)}
            onType={setTyped}
          />
          <div role="status">{typed !== '' && <Note>{texts.found(fitting.size)}</Note>}</div>
        </FormBody>
      )}
      {children(found)}
    </>
  );
}
