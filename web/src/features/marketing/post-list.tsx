import type { Reading } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { Shown } from '../../parts/shown.tsx';
import { Button, Item, List, Note, Section } from '../../ui/page.tsx';
import { channelName, type Post, useChannels, useMoment } from './facts.ts';
import { PostDialog } from './post-dialog.tsx';

/** It stays open with what was typed, also when a colleague moved the post out of every list here. */
export function OpenedPost({
  seen,
  all,
  zone,
  onClose,
}: {
  /** The post as it was when it was opened. */
  seen: Post;
  all: readonly Post[];
  zone: string;
  onClose: () => void;
}) {
  const channels = useChannels();
  const latest = all.find(({ post_id }) => post_id === seen.post_id);
  const post = latest ?? seen;
  if (channels === undefined) {
    return null;
  }
  return (
    <PostDialog
      post={post}
      isGone={latest === undefined}
      channel={channels.find(({ channel_id }) => channel_id === post.channel_id)}
      zone={zone}
      onClose={onClose}
    />
  );
}

const LONGEST = 80;
const shortened = (text: string): string =>
  text.length > LONGEST ? `${text.slice(0, LONGEST).trimEnd()}…` : text;

/** A few words by which people know the post. */
export function useWords(): (post: Post) => string {
  const texts = useMessages().marketingPage;
  return ({ body }) => shortened(body.title || body.text || '') || texts.noText;
}

export function useNames(): (post: Post) => string {
  const texts = useMessages().marketingPage;
  const channels = useChannels();
  return ({ channel_id }) => {
    if (channels === undefined) {
      return '';
    }
    const channel = channels.find((one) => one.channel_id === channel_id);
    return channel === undefined ? texts.gone : channelName(channel);
  };
}

/** Nothing at all where there are none. */
export function PostList({
  title,
  reading,
  zone,
  onOpen,
  withState = false,
}: {
  title: string;
  reading: Reading<readonly Post[]>;
  zone: string;
  onOpen: (post: Post) => void;
  /** For a list with posts in different states. */
  withState?: boolean;
}) {
  const texts = useMessages().marketingPage;
  const nameOf = useNames();
  const wordsOf = useWords();
  const inWords = useMoment(zone);
  const { outcome } = reading;
  if (outcome === undefined) {
    return null;
  }
  if (outcome.type !== 'ok') {
    return (
      <Section title={title}>
        <Shown reading={reading}>{() => null}</Shown>
      </Section>
    );
  }
  const posts = outcome.value;
  if (posts.length === 0) {
    return null;
  }
  return (
    <Section title={title}>
      <List>
        {posts.map((post) => {
          const { problems, publish_at } = post;
          const facts = [
            nameOf(post),
            ...(withState ? [texts.states[post.state]] : []),
            ...(publish_at == null ? [] : [inWords(publish_at)]),
            ...(problems.length === 0 ? [] : [texts.toFix(problems.length)]),
          ];
          return (
            <Item key={post.post_id}>
              <Button
                quiet
                onPress={() => {
                  onOpen(post);
                }}
              >
                {wordsOf(post)}
              </Button>
              <Note>{facts.join(' · ')}</Note>
            </Item>
          );
        })}
      </List>
    </Section>
  );
}
