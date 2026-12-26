import { Link } from '@tanstack/react-router';
import type { ReactNode } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { ChoicesField } from '../../parts/form.tsx';
import { can, canFor, useMe } from '../../parts/me.ts';
import { type Channel, channelName, useChannels } from './facts.ts';
import { KINDS, PostFields, readBody, readKind } from './post-fields.tsx';

/** Opens the form, for whoever may write somewhere. */
export function WritePost({ label, idea }: { label: string; idea?: Schemas['IdeaInfo'] }) {
  const me = useMe();
  const channels = useChannels();
  if (channels === undefined || !can(me, 'marketing.edit')) {
    return null;
  }
  const own = channels.filter(({ studio_id }) => canFor(me, 'marketing.edit', studio_id));
  return (
    <OpenForm
      label={label}
      {...(idea === undefined ? {} : { said: `${label}: ${idea.title}`, title: idea.title })}
    >
      {(close, cancel) => (
        <WriteForm
          channels={own}
          {...(idea === undefined ? {} : { idea })}
          cancel={cancel}
          onDone={close}
        />
      )}
    </OpenForm>
  );
}

/** The same post for one channel or several. Each can then be changed on its own. */
function WriteForm({
  channels,
  idea,
  cancel,
  onDone,
}: {
  channels: readonly Channel[];
  /** What it is made from. Its note is where the text begins. */
  idea?: Schemas['IdeaInfo'];
  cancel: ReactNode;
  onDone: () => void;
}) {
  const texts = useMessages().marketingPage;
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
        channels={channels}
      />
    </ActForm>
  );
}
