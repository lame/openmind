import { Link } from '@tanstack/react-router';
import type { ReactNode } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { inLanguage } from '../../domain/copy.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { useOwnLanguage } from '../../parts/company.ts';
import { canFor, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { Item, List, Note, Onward, Page, Prose, Section } from '../../ui/page.tsx';
import { useCopyOf, useLength, Watch } from './watch.tsx';

type Video = Schemas['VideoShown'];

/** What someone can watch, and what would open the rest. */
export function VideosPage({ signIn }: { signIn: ReactNode }) {
  const messages = useMessages();
  const texts = messages.videosPage;
  const me = useMe();
  return (
    <Page title={texts.title}>
      {canFor(me, 'offer.edit', null) && (
        <Onward>
          <Link to="/videos/manage">{messages.videosOfficePage.manage}</Link>
        </Onward>
      )}
      <Shown reading={useRead('/api/v1/videos')}>
        {({ items }) =>
          items.length === 0 ? (
            me === null ? null : (
              <p>{texts.none}</p>
            )
          ) : (
            <List>
              {items.map((video) => (
                <OneVideo key={video.video_id} video={video} />
              ))}
            </List>
          )
        }
      </Shown>
      {me === null && (
        <Section title={texts.signInHere}>
          <p>{texts.signIn}</p>
          {signIn}
        </Section>
      )}
    </Page>
  );
}

function OneVideo({ video }: { video: Video }) {
  const { video_id, copy, seconds, may_watch } = video;
  const { title, description } = useCopyOf()(copy);
  const length = useLength()(seconds);
  return (
    <Item actions={may_watch && <Watch videoId={video_id} title={title} />}>
      <strong>{title}</strong>
      {length !== '' && <Note>{length}</Note>}
      {description !== '' && <Prose>{description}</Prose>}
      {!may_watch && <Closed video={video} />}
    </Item>
  );
}

function Closed({ video: { comes_with } }: { video: Video }) {
  const texts = useMessages().videosPage;
  const language = useLanguage();
  const own = useOwnLanguage();
  const names = comes_with.map(({ name }) => inLanguage(name, language, own) ?? '…');
  const list = new Intl.ListFormat(language, { type: 'disjunction' });
  return names.length === 0 ? (
    <Note>{texts.notYet}</Note>
  ) : (
    <Note>
      {texts.comesWith(list.format(names))} <Link to="/prices">{texts.toPrices}</Link>
    </Note>
  );
}
