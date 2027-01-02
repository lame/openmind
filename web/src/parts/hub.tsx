import { Link, useLocation, useMatches, useNavigate, useSearch } from '@tanstack/react-router';
import { type ReactNode, useEffect, useId, useRef, useState } from 'react';
import { isMeant } from '../domain/find.ts';
import { useMessages } from '../i18n/context.ts';
import { Input } from '../ui/field.tsx';
import { Page, Tabs } from '../ui/page.tsx';
import {
  allPartsOf,
  type Bucket,
  BUCKETS,
  type Destination,
  destinationsFor,
  type Hub,
  type PartOfHub,
  partsOf,
} from './destinations.ts';
import style from './hub.module.css';
import { useMe } from './me.ts';
import { useIsNarrow } from './narrow.ts';
import { ToDestination } from './to-destination.tsx';

const useTitle = (hub: Hub): string => {
  const { settingsPage, marketingPage } = useMessages();
  return { settings: settingsPage, marketing: marketingPage }[hub].title;
};

/** What the parts of the settings and of marketing have around them: a way back, and a title. */
export function HubPage({ hub, children }: { hub: Hub; children: ReactNode }) {
  const messages = useMessages();
  const me = useMe();
  const title = useTitle(hub);
  // Of what is shown, not of where one is on the way to.
  const shown = useMatches({ select: (all) => all.at(-1)?.pathname ?? '' });
  const pathname = shown.replace(/(.)\/$/, '$1');
  const home = `/${hub}` as const;
  // Also for who may not see it. The server tells them so.
  const part = allPartsOf(hub).find(({ to }) => `${pathname}/`.startsWith(`${to}/`));
  const name = part?.name(messages) ?? title;
  // Each is a page of its own, so the focus goes to its title.
  return (
    <Page
      key={pathname}
      wide={hub === 'marketing' || pathname === home}
      title={name}
      of={title}
      back={part && <Back hub={hub} part={part} isOpen={part.to === pathname} />}
    >
      {part?.to === pathname && (
        <Others
          open={part}
          parts={partsOf(hub, me).filter(({ bucket }) => bucket === part.bucket)}
        />
      )}
      {children}
    </Page>
  );
}

/** From a part to the list of all, and from what stands under a part to that part. */
function Back({ hub, part, isOpen }: { hub: Hub; part: PartOfHub; isOpen: boolean }) {
  const messages = useMessages();
  const title = useTitle(hub);
  const isNarrow = useIsNarrow();
  const exact = { exact: true };
  return isOpen ? (
    // Where the groups are folded, the one it stands in opens again.
    <Link to={`/${hub}`} hash={isNarrow ? part.bucket : ''} activeOptions={exact}>
      {title}
    </Link>
  ) : (
    <Link to={part.to} activeOptions={exact}>
      {part.name(messages)}
    </Link>
  );
}

/** What belongs together is one step away, where there is room for it. */
function Others({ open, parts }: { open: PartOfHub; parts: readonly PartOfHub[] }) {
  const messages = useMessages();
  const { others, buckets } = messages.partsPage;
  return parts.length < 2 ? null : (
    <div className={style['others']}>
      <Tabs label={others(buckets[open.bucket])} open={open.name(messages)}>
        {parts.map(({ key, to, name }) => (
          <Link key={key} to={to}>
            {name(messages)}
          </Link>
        ))}
      </Tabs>
    </div>
  );
}

/** As many as one sees at a glance. Where there are more, they can be searched, and a phone shows their groups first. */
const FEW = 6;

/** The first page of the settings or of marketing: all its parts, with what each is for. */
export function HubParts({ hub }: { hub: Hub }) {
  const { nothing } = useMessages().partsPage;
  const me = useMe();
  const parts = partsOf(hub, me);
  if (parts.length === 0) {
    return me === undefined ? null : <p>{nothing}</p>;
  }
  return parts.length > FEW ? (
    <Searched hub={hub} parts={parts} />
  ) : (
    <All hub={hub} parts={parts} />
  );
}

interface Parts {
  hub: Hub;
  parts: readonly PartOfHub[];
}

function Searched({ hub, parts }: Parts) {
  const messages = useMessages();
  const me = useMe();
  const { find, found, notFound, buckets, about, also } = messages.partsPage;
  const isNarrow = useIsNarrow();
  const results = useRef<HTMLDivElement>(null);
  const navigate = useNavigate();
  const { find: asked } = useSearch({ strict: false });
  const before = typeof asked === 'string' ? asked : '';
  const [typed, setTyped] = useState(before);
  const sought = typed.trim();
  const texts = ({ key, name }: Destination) => [
    name(messages),
    textOf(about, key),
    also[key] ?? '',
  ];
  const named = parts.filter((one) => isMeant(sought, texts(one)));
  // The name of a group only where nothing else fits, or "price" would find all of "Classes and prices".
  const fitting =
    named.length > 0 ? named : parts.filter(({ bucket }) => isMeant(sought, [buckets[bucket]]));
  const beyond =
    sought === ''
      ? []
      : destinationsFor(me, undefined).filter(
          (one) =>
            one.kind === 'page' &&
            one.key !== hub &&
            one.under !== hub &&
            isMeant(sought, texts(one)),
        );
  const count = fitting.length + beyond.length;
  const said = count === 0 ? notFound(sought) : found(count);
  return (
    <>
      <div role="search" className={style['search']}>
        <Input
          name="find"
          type="search"
          label={find[hub]}
          autoComplete="off"
          value={before}
          onType={(text) => {
            setTyped(text);
            // For the browser's way back from what was found.
            void navigate({
              to: '.',
              search: (all) => ({ ...all, find: text.trim() || undefined }),
              hash: true,
              replace: true,
              resetScroll: false,
              hashScrollIntoView: false,
            });
          }}
          onKey={(key) => {
            if (key === 'Enter' && sought !== '') {
              const [first, ...others] = results.current?.querySelectorAll('a') ?? [];
              if (others.length === 0) {
                first?.click();
              } else {
                first?.focus();
              }
            }
          }}
        />
        <p role="status">{sought !== '' && said}</p>
      </div>
      <div ref={results}>
        <All hub={hub} parts={fitting} isFolded={isNarrow && sought === ''} />
        {beyond.length > 0 && <Elsewhere pages={beyond} />}
      </div>
    </>
  );
}

function All({ hub, parts, isFolded = false }: Parts & { isFolded?: boolean }) {
  const all = useRef<HTMLDivElement>(null);
  const byHand = useRef('');
  const hash = useLocation({ select: (at) => at.hash });
  // To the group that the address names, such as `/settings#data`. One that somebody opened stays where it is.
  useEffect(() => {
    if (hash !== '' && hash !== byHand.current) {
      all.current?.querySelector(`#${CSS.escape(hash)}`)?.scrollIntoView();
    }
  }, [hash]);
  return (
    <div ref={all} className={style['buckets']}>
      {BUCKETS[hub]
        .map((bucket) => ({ bucket, parts: parts.filter((one) => one.bucket === bucket) }))
        .filter((one) => one.parts.length > 0)
        .map((one) =>
          isFolded ? (
            <FoldedBucket
              key={one.bucket}
              {...one}
              isNamed={hash === one.bucket}
              onHand={(opened) => {
                byHand.current = opened;
              }}
            />
          ) : (
            <OneBucket key={one.bucket} {...one} />
          ),
        )}
    </div>
  );
}

const textOf = (texts: Readonly<Record<string, string>>, key: string): string => texts[key] ?? '';

/** What someone looked for here and is on another page, each with the group of the menu that it is in. */
function Elsewhere({ pages }: { pages: readonly Destination[] }) {
  const { partsPage, staffMenu } = useMessages();
  const id = useId();
  return (
    <section className={style['bucket']} aria-labelledby={id}>
      <h2 id={id}>{partsPage.elsewhere}</h2>
      <ul role="list">
        {pages.map((one) => (
          <li key={one.key}>
            <ToDestination one={one} />
            <small>{textOf(staffMenu.groups, one.group)}</small>
          </li>
        ))}
      </ul>
    </section>
  );
}

interface InOneBucket {
  bucket: Bucket;
  parts: readonly PartOfHub[];
}

function OneBucket({ bucket, parts }: InOneBucket) {
  const { buckets } = useMessages().partsPage;
  const id = useId();
  return (
    <section id={bucket} className={style['bucket']} aria-labelledby={id}>
      <h2 id={id}>{buckets[bucket]}</h2>
      <Lines parts={parts} />
    </section>
  );
}

/** Only its name and what is in it, until someone opens it. The address says which one was opened last, for the way back. */
function FoldedBucket({
  bucket,
  parts,
  isNamed,
  onHand,
}: InOneBucket & {
  /** By the address. */
  isNamed: boolean;
  onHand: (opened: Bucket | '') => void;
}) {
  const messages = useMessages();
  const navigate = useNavigate();
  const place = useRef<HTMLDetailsElement>(null);
  useEffect(() => {
    if (isNamed) {
      place.current?.toggleAttribute('open', true);
    }
  }, [isNamed]);
  const keep = (isOpen: boolean) => {
    // Another one may be open too, and then closing this one changes nothing.
    if (isOpen !== isNamed) {
      onHand(isOpen ? bucket : '');
      void navigate({
        to: '.',
        search: true,
        hash: isOpen ? bucket : '',
        replace: true,
        resetScroll: false,
        hashScrollIntoView: false,
      });
    }
  };
  return (
    <details
      ref={place}
      id={bucket}
      className={style['bucket']}
      onToggle={(event) => {
        keep(event.currentTarget.open);
      }}
    >
      <summary>
        <h2>{messages.partsPage.buckets[bucket]}</h2>
        <small>{parts.map(({ name }) => name(messages)).join(' · ')}</small>
      </summary>
      <Lines parts={parts} />
    </details>
  );
}

function Lines({ parts }: { parts: readonly PartOfHub[] }) {
  const messages = useMessages();
  const { about } = messages.partsPage;
  return (
    <ul role="list">
      {parts.map(({ key, to, name }) => (
        <li key={key}>
          <Link to={to}>{name(messages)}</Link>
          <small>{about[key]}</small>
        </li>
      ))}
    </ul>
  );
}
