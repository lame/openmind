import { Link } from '@tanstack/react-router';
import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm } from '../../parts/act.tsx';
import { ChoicesField } from '../../parts/form.tsx';
import { canFor, type Me, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { type Channel, channelName } from './facts.ts';
import { Onward } from '../../ui/page.tsx';
import { PostFields } from './post-fields.tsx';
import { KINDS, readBody, readKind } from './said.ts';

interface WriteFacts {
  /** What it is made from. Its note is where the text begins. */
  readonly idea?: Schemas['IdeaInfo'];
  readonly cancel: ReactNode;
  readonly onDone: () => void;
}

/** The same post for one channel or several. Each can then be changed on its own. */
export function WriteForm(facts: WriteFacts) {
  const { loading } = useMessages();
  const reading = useRead('/api/v1/marketing/channels');
  const me = useMe();
  return (
    <>
      <Shown reading={reading}>
        {({ items }) =>
          me === undefined ? (
            <p role="status">{loading}</p>
          ) : (
            <WriteTo me={me} all={items} {...facts} />
          )
        }
      </Shown>
      {reading.outcome?.type !== 'ok' && facts.cancel}
    </>
  );
}

interface Known {
  readonly me: Me | null;
  readonly all: readonly Channel[];
}

function WriteTo({ me, all, idea, cancel, onDone }: WriteFacts & Known) {
  const texts = useMessages().marketingPage;
  // As they were when it was opened, so that what is typed stays when one is removed.
  const [channels] = useState(() =>
    all.filter(({ studio_id }) => canFor(me, 'marketing.edit', studio_id)),
  );
  const [first] = channels;
  if (first === undefined) {
    return (
      <>
        <p>{texts.noChannels}</p>
        <Onward>
          <Link to="/marketing/channels">{texts.toChannels}</Link>
        </Onward>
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
