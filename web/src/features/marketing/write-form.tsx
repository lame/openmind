import { Link } from '@tanstack/react-router';
import type { ReactNode } from 'react';
import { useMessages } from '../../i18n/context.ts';
import { ActForm } from '../../parts/act.tsx';
import { ChoicesField } from '../../parts/form.tsx';
import { type Channel, channelName } from './facts.ts';
import { KINDS, PostFields, readBody, readKind } from './post-fields.tsx';

/** The same post for one channel or several. Each can then be changed on its own. */
export function WriteForm({
  channels,
  cancel,
  onDone,
}: {
  channels: readonly Channel[];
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
        idea_id: null,
        plan_id: null,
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
      <PostFields kinds={KINDS} kind="image" body={{}} />
    </ActForm>
  );
}
