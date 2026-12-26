import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import {
  fitting,
  folded,
  frameWidth,
  hasAddress,
  isCutIn,
  type Misfit,
} from '../../domain/look.ts';
import { useMessages } from '../../i18n/context.ts';
import { fill } from '../../i18n/fill.ts';
import { Shown as Reads } from '../../parts/shown.tsx';
import { Looks, Opens, PostCard, type Shown } from '../../ui/look.tsx';
import { Button, Note } from '../../ui/page.tsx';
import { type Channel, channelName, type Media } from './facts.ts';
import { type Kind, pickedOf, readKind, useSaid } from './said.ts';

type Rules = Schemas['NetworkInfo']['rules'];
type Rule = Rules['kinds'][number];

interface PostWords {
  readonly kind: Kind;
  readonly title: string;
  readonly text: string;
  /** The ids of its pictures and videos, in their order. */
  readonly media: readonly string[];
}

/** Follows the form around it. */
export function LookOfForm({
  channels,
  isNew,
  media,
}: {
  channels: readonly Channel[];
  isNew: boolean;
  /** Picking one is no typing, so the form does not tell of it. */
  media: readonly string[];
}) {
  const { place, said } = useSaid();
  return (
    <div ref={place}>
      {said && (
        <LookOf
          channels={pickedOf(channels, said, isNew)}
          post={{
            kind: readKind(said),
            title: said.text('body.title'),
            text: said.text('body.text'),
            media,
          }}
        />
      )}
    </div>
  );
}

/** A post as those who scroll by will see it, at each place it goes to. */
export function LookOf({ channels, post }: { channels: readonly Channel[]; post: PostWords }) {
  const texts = useMessages().marketingPage.look;
  return (
    <Opens title={texts.title}>
      {() => (
        <>
          <Note>{channels.length === 0 ? texts.nowhere : texts.rough}</Note>
          <Cards channels={channels} post={post} />
        </>
      )}
    </Opens>
  );
}

function Cards({ channels, post }: { channels: readonly Channel[]; post: PostWords }) {
  const networks = useRead('/api/v1/marketing/networks');
  const all = useRead('/api/v1/marketing/media');
  return (
    <Reads reading={networks}>
      {({ items }) => (
        <Reads reading={all}>
          {(known) => (
            <Looks>
              {channels.map((channel) => (
                <Card
                  key={channel.channel_id}
                  name={channelName(channel)}
                  rules={items.find(({ network }) => network === channel.network)?.rules}
                  post={post}
                  media={post.media.flatMap((id) =>
                    known.items.filter(({ media_id }) => media_id === id),
                  )}
                />
              ))}
            </Looks>
          )}
        </Reads>
      )}
    </Reads>
  );
}

interface CardFacts {
  readonly name: string;
  readonly post: PostWords;
  readonly media: readonly Media[];
}

function Card({ rules, ...facts }: CardFacts & { rules: Rules | undefined }) {
  const texts = useMessages().marketingPage;
  const rule = rules?.kinds.find(({ kind }) => kind === facts.post.kind);
  return rules === undefined || rule === undefined ? (
    <Note>
      {facts.name}: {texts.problems.kind_not_possible}
    </Note>
  ) : (
    <CardOf rule={rule} links={rules.links} {...facts} />
  );
}

function CardOf({
  name,
  post,
  media,
  rule,
  links,
}: CardFacts & { rule: Rule; links: Rules['links'] }) {
  const texts = useMessages().marketingPage.look;
  const { shown: taken, misfits } = fitting(media, rule.media);
  const [at, setAt] = useState(0);
  // Fewer may be picked by now than when this one was turned to.
  const place = at < taken.length ? at : 0;
  const words = rule.text ? post.text : '';
  const { shown, isCut } = folded(words, rule.look.letters_shown ?? null);
  const picture = pictureAt(taken, place, rule);
  return (
    <PostCard
      name={name}
      picture={picture}
      title={rule.title === 'none' ? '' : post.title}
      text={shown}
      more={isCut ? texts.more : undefined}
      isScreen={rule.look.frame.type === 'screen'}
    >
      {taken.length > 1 && (
        <Button
          quiet
          onPress={() => {
            setAt((place + 1) % taken.length);
          }}
        >
          {texts.next(place + 1, taken.length)}
        </Button>
      )}
      <ToKnow
        misfits={misfits}
        isCut={picture?.fills === true}
        noTap={links === 'only_in_profile' && hasAddress(words)}
      />
    </PostCard>
  );
}

function ToKnow({
  misfits,
  isCut,
  noTap,
}: {
  misfits: readonly Misfit[];
  isCut: boolean;
  noTap: boolean;
}) {
  const { look: texts, problems } = useMessages().marketingPage;
  return (
    <>
      {misfits.map(({ type, facts }) => (
        <Note key={`${type} ${String(facts['place'])}`}>{fill(problems[type], facts)}</Note>
      ))}
      {isCut && <Note>{texts.isCut}</Note>}
      {noTap && <Note>{texts.noTap}</Note>}
    </>
  );
}

function pictureAt(media: readonly Media[], place: number, { look }: Rule): Shown | undefined {
  const [first] = media;
  const medium = media[place];
  if (first === undefined || medium === undefined) {
    return undefined;
  }
  const width = frameWidth(look.frame, first);
  return {
    medium,
    width,
    fills: isCutIn(look.frame, width, medium),
    hasBars: look.frame.type !== 'feed',
  };
}
