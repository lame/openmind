import { Link, useMatches } from '@tanstack/react-router';
import { type ReactNode, useId } from 'react';
import { useMessages } from '../i18n/context.ts';
import { Page } from '../ui/page.tsx';
import {
  allPartsOf,
  type Bucket,
  BUCKETS,
  type Hub,
  type PartOfHub,
  partsOf,
} from './destinations.ts';
import style from './hub.module.css';
import { useMe } from './me.ts';

const useTitle = (hub: Hub): string => {
  const { settingsPage, marketingPage } = useMessages();
  return { settings: settingsPage, marketing: marketingPage }[hub].title;
};

/** What the parts of the settings and of marketing have around them: a way back, and a title. */
export function HubPage({ hub, children }: { hub: Hub; children: ReactNode }) {
  const messages = useMessages();
  const title = useTitle(hub);
  // Of what is shown, not of where one is on the way to.
  const shown = useMatches({ select: (all) => all.at(-1)?.pathname ?? '' });
  const pathname = shown.replace(/(.)\/$/, '$1');
  const home = `/${hub}` as const;
  // Also for who may not see it. The server tells them so.
  const part = allPartsOf(hub).find(({ to }) => `${pathname}/`.startsWith(`${to}/`));
  const name = part?.name(messages) ?? title;
  const back = part?.to === pathname ? { to: home, name: title } : part && { to: part.to, name };
  // Each is a page of its own, so the focus goes to its title.
  return (
    <Page
      key={pathname}
      wide={hub === 'marketing' || pathname === home}
      title={name}
      of={title}
      back={
        back && (
          <Link to={back.to} activeOptions={{ exact: true }}>
            {back.name}
          </Link>
        )
      }
    >
      {children}
    </Page>
  );
}

/** The first page of the settings or of marketing: all its parts, with what each is for. */
export function HubParts({ hub }: { hub: Hub }) {
  const { nothing } = useMessages().partsPage;
  const me = useMe();
  const parts = partsOf(hub, me);
  if (parts.length === 0) {
    return me === undefined ? null : <p>{nothing}</p>;
  }
  return (
    <div className={style['buckets']}>
      {BUCKETS[hub].map((bucket) => (
        <OneBucket
          key={bucket}
          bucket={bucket}
          parts={parts.filter((one) => one.bucket === bucket)}
        />
      ))}
    </div>
  );
}

function OneBucket({ bucket, parts }: { bucket: Bucket; parts: readonly PartOfHub[] }) {
  const messages = useMessages();
  const { buckets, about } = messages.partsPage;
  const id = useId();
  return parts.length === 0 ? null : (
    <section className={style['bucket']} aria-labelledby={id}>
      <h2 id={id}>{buckets[bucket]}</h2>
      <ul role="list">
        {parts.map(({ key, to, name }) => (
          <li key={key}>
            <Link to={to}>{name(messages)}</Link>
            <small>{about[key]}</small>
          </li>
        ))}
      </ul>
    </section>
  );
}
