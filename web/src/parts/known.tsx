import type { ReactNode } from 'react';
import { useMessages } from '../i18n/context.ts';
import { type Me, useMe } from './me.ts';

/** How a visitor signs in, and how someone new says their name. */
export interface Entry {
  readonly signIn: ReactNode;
  readonly name: ReactNode;
}

/** For what only someone with a name can do. Anyone else signs in right here, and stays. */
export function Known({
  entry,
  why,
  children,
}: {
  entry: Entry;
  /** Said to a visitor. */
  why: string;
  children: (me: Me) => ReactNode;
}) {
  const messages = useMessages();
  const me = useMe();
  if (me === undefined) {
    return <p role="status">{messages.loading}</p>;
  }
  if (me === null) {
    return (
      <>
        <p>{why}</p>
        {entry.signIn}
      </>
    );
  }
  return me.given_name === '' ? entry.name : children(me);
}
