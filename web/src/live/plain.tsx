import type { ReactNode } from 'react';
import { inLanguage } from '../domain/copy.ts';
import { Page, Stack } from '../ui/page.tsx';
import style from './live.module.css';
import type { EventInfo } from './visit.ts';
import { useSpoken } from './words.ts';

/** The title of what someone comes to. */
export function useTitle(event: EventInfo): string {
  const { language } = useSpoken();
  return inLanguage(event.copy, language, event.language)?.title ?? event.company;
}

/** A page with one thing to say. What comes by itself is said to a screen reader too. */
export function Plain({
  title,
  isNews = false,
  children,
}: {
  title: string;
  isNews?: boolean;
  children?: ReactNode;
}) {
  return (
    <Page title={title}>
      <Stack>{children}</Stack>
      {isNews && (
        <span role="status" className={style['unseen']}>
          {title}
        </span>
      )}
    </Page>
  );
}

export function Coming() {
  const { page } = useSpoken().texts;
  return (
    <p>
      <a href="/">{page.whatIsNext}</a>
    </p>
  );
}
