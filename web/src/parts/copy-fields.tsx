import { Fragment, type ReactNode } from 'react';
import type { Typed } from '../domain/typed.ts';
import { useLanguage } from '../i18n/context.ts';
import { useOwnLanguage } from './company.ts';
import { useKeptLanguages } from './kept.tsx';

/** The languages a text is asked for in: the company's own, then the reader's, then those it has. */
export function useCopyLanguages(now: Readonly<Record<string, unknown>>): string[] {
  const own = useOwnLanguage();
  const language = useLanguage();
  const others = own.startsWith(language) ? [] : [language];
  const typed = useKeptLanguages();
  return [...new Set([own, ...others, ...Object.keys(now), ...typed])];
}

/** The first language has the names that the server uses, so its mistakes are shown there. */
const fieldsOf = (path: string, tag: string, at: number): string =>
  at === 0 ? path : `${path}.${tag}`;

/** What was typed, by language. Another language may stay empty. The first one is needed. */
export function readCopies<Copy>(
  typed: Typed,
  { path, languages, title }: { path: string; languages: readonly string[]; title: string },
  read: (text: (field: string) => string) => Copy,
): Record<string, Copy> {
  const said = languages.map((tag, at) => {
    const fields = fieldsOf(path, tag, at);
    const text = (field: string): string => typed.text(`${fields}.${field}`);
    return { tag, isKept: at === 0 || text(title) !== '', copy: read(text) };
  });
  return Object.fromEntries(
    said.filter(({ isKept }) => isKept).map(({ tag, copy }) => [tag, copy]),
  );
}

/**
 * The titles that are missing although something else was typed in their language. Without a title
 * the language is left out, so nobody would hear that the rest is lost.
 */
export function untitled(
  typed: Typed,
  { path, languages, title }: { path: string; languages: readonly string[]; title: string },
  others: (fields: string, tag: string) => readonly string[],
): string[] {
  return languages.flatMap((tag, at) => {
    const fields = fieldsOf(path, tag, at);
    const isSaid = others(fields, tag).some((name) => typed.text(name) !== '');
    return isSaid && typed.text(`${fields}.${title}`) === '' ? [`${fields}.${title}`] : [];
  });
}

/** The name of a language, such as "Spanish", in the reader's language. */
export function useLanguageNames(): (tag: string) => string {
  const names = new Intl.DisplayNames([useLanguage()], { type: 'language' });
  return (tag) => names.of(tag) ?? tag;
}

/** The same fields once for each language. */
export function InLanguages({
  path,
  languages,
  children,
}: {
  path: string;
  languages: readonly string[];
  children: (one: { tag: string; fields: string; label: (label: string) => string }) => ReactNode;
}) {
  const nameOf = useLanguageNames();
  return languages.map((tag, at) => (
    <Fragment key={tag}>
      {children({
        tag,
        fields: fieldsOf(path, tag, at),
        label: (label) => (languages.length > 1 ? `${label} · ${nameOf(tag)}` : label),
      })}
    </Fragment>
  ));
}
