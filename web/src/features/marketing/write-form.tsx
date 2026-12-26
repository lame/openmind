import { Link } from '@tanstack/react-router';
import type { ReactNode } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm } from '../../parts/act.tsx';
import { ChoicesField } from '../../parts/form.tsx';
import { canFor, useMe } from '../../parts/me.ts';
import { channelName, useChannels } from './facts.ts';
import { KINDS, PostFields, readBody, readKind } from './post-fields.tsx';

/** The same post for one channel or several. Each can then be changed on its own. */
export function WriteForm({
  idea,
  cancel,
  onDone,
}: {
  /** What it is made from. Its note is where the text begins. */
  idea?: Schemas['IdeaInfo'];
  cancel: ReactNode;
  onDone: () => void;
}) {
  const messages = useMessages();
  const texts = messages.marketingPage;
  const me = useMe();
  const all = useChannels();
  if (all === undefined) {
    return (
      <>
        <p role="status">{messages.loading}</p>
        {cancel}
      </>
    );
  }
  const channels = all.filter(({ studio_id }) => canFor(me, 'marketing.edit', studio_id));
  const [first] = channels;
  if (first === undefined) {
    return (
      <>
        <p>{texts.noChannels}</p>
        <p>
          <Link to="/marketing/channels">{texts.toChannels}</Link>
        </p>
        {cancel}
      </>
    );
  }
  return (
    <ActForm
      path="/api/v1/marketing/posts/create"
      submit={texts.saveDraft}
      read={(typed) => ({
        channel_ids: typed.all('channel_ids'),
        kind: readKind(typed),
        body: readBody(typed),
        idea_id: idea?.idea_id ?? null,
        plan_id: typed.maybe('plan_id'),
      })}
      onDone={onDone}
      more={cancel}
    >
      <ChoicesField
        kind="any"
        name="channel_ids"
        label={texts.where}
        chosen={channels.length === 1 ? [first.channel_id] : []}
        choices={channels.map((channel) => [channel.channel_id, channelName(channel)])}
      />
      <PostFields
        kinds={KINDS}
        kind="image"
        body={{ text: idea?.note ?? '' }}
        plan={idea?.plan_id ?? null}
        isNew
        channels={channels}
      />
    </ActForm>
  );
}
