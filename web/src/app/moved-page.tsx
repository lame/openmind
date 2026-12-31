import { useMessages } from '../i18n/context.ts';
import { Page } from '../ui/page.tsx';
import type { Moved } from './moved.ts';

/** Shown while the browser goes to a new address, or when it is one we may not follow. */
export function MovedPage({ moved: { address, place } }: { moved: Moved }) {
  const messages = useMessages();
  return (
    <Page title={messages.movedTitle}>
      {place === null ? <p>{address}</p> : <a href={place}>{address}</a>}
    </Page>
  );
}

/** Shown to a page that is opened while the studio stands still. */
export function MovingPage() {
  const messages = useMessages();
  return (
    <Page title={messages.movingTitle}>
      <p role="status">{messages.movingWhy}</p>
    </Page>
  );
}
