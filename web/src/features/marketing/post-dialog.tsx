import { type ReactNode, useState } from 'react';
import { useRead } from '../../api/hooks.ts';
import { type OnClock, onClock } from '../../domain/days.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm } from '../../parts/act.tsx';
import { LongTextField, TextField } from '../../parts/form.tsx';
import { useMe } from '../../parts/me.ts';
import { usePlatform } from '../../platform/platform.ts';
import { Thumb, Thumbs, Words } from '../../ui/media.tsx';
import { Alert, Button, Dialog, Note, Row } from '../../ui/page.tsx';
import {
  type Channel,
  channelName,
  type Deed,
  deedsFor,
  type Post,
  useMedia,
  useMoment,
  useProblems,
} from './facts.ts';
import {
  KINDS,
  PostFields,
  readBody,
  readKind,
  readWhen,
  type WhenChoice,
  WhenFields,
} from './post-fields.tsx';

interface About {
  readonly post: Post;
  readonly channel: Channel | undefined;
  /** The clock of the company. */
  readonly zone: string;
}

/** One post, and what can be done with it. */
export function PostDialog({
  isGone,
  onClose,
  ...about
}: About & {
  /** It is in no list on the page any more, as a colleague moved it on. */
  isGone: boolean;
  onClose: () => void;
}) {
  const texts = useMessages().marketingPage;
  // The post as it was when they began: what they approve or change is what they saw.
  const [doing, setDoing] = useState<{ deed: Deed; post: Post }>();
  const { channel, post } = about;
  const goBack = () => {
    if (isGone) {
      onClose();
    }
    setDoing(undefined);
  };
  const back = (
    <Button quiet onPress={goBack}>
      {texts.goBack}
    </Button>
  );
  const DeedForm = doing && FORMS[doing.deed];
  return (
    <Dialog
      // Each step is a new one, so that the keyboard starts in it.
      key={doing?.deed ?? 'post'}
      title={channel === undefined ? texts.gone : channelName(channel)}
      onClose={onClose}
    >
      {DeedForm === undefined ? (
        <Overview
          {...about}
          onDo={(deed) => {
            setDoing({ deed, post });
          }}
          onClose={onClose}
        />
      ) : (
        // After a change it is shown again, as it may still need something.
        <DeedForm
          {...about}
          post={doing?.post ?? post}
          back={back}
          onDone={doing?.deed === 'change' ? goBack : onClose}
        />
      )}
    </Dialog>
  );
}

function Overview({
  onDo,
  onClose,
  ...about
}: About & { onDo: (deed: Deed) => void; onClose: () => void }) {
  const messages = useMessages();
  const texts = messages.marketingPage;
  const { post, channel } = about;
  const problems = useProblems(post);
  return (
    <>
      {channel === undefined && <Note>{texts.goneMeans}</Note>}
      <Facts {...about} />
      <Content post={post} />
      {problems.length > 0 && (
        <ul>
          {problems.map((problem) => (
            <li key={problem}>{problem}</li>
          ))}
        </ul>
      )}
      <Row>
        {deedsFor(useMe(), post, channel).map((deed) => (
          <Button
            key={deed}
            quiet
            onPress={() => {
              onDo(deed);
            }}
          >
            {texts.deeds[deed]}
          </Button>
        ))}
        <Button quiet onPress={onClose}>
          {messages.close}
        </Button>
      </Row>
    </>
  );
}

function Facts({ post, zone }: About) {
  const texts = useMessages().marketingPage;
  const inWords = useMoment(zone);
  const at = post.published_at ?? post.publish_at;
  const facts = [texts.states[post.state], texts.kinds[post.kind], ...(at ? [inWords(at)] : [])];
  return (
    <>
      <p>{facts.join(' · ')}</p>
      {post.approver_note && <Alert>{texts.sentBack(post.approver_note)}</Alert>}
      {post.link && (
        <p>
          <a href={post.link} target="_blank" rel="noreferrer">
            {texts.open}
          </a>
        </p>
      )}
    </>
  );
}

/** What it says and shows, ready to be posted by hand. */
function Content({ post }: { post: Post }) {
  const texts = useMessages().marketingPage;
  const media = useMedia() ?? [];
  const { title, text, first_comment, media: ids } = post.body;
  const shown = ids.flatMap((id) => media.filter(({ media_id }) => media_id === id));
  const isDue = ['scheduled', 'reminded', 'failed'].includes(post.state);
  return (
    <>
      {title && (
        <p>
          <strong>{title}</strong>
        </p>
      )}
      {text && <Words>{text}</Words>}
      <Thumbs>
        {shown.map((medium) => (
          <Thumb key={medium.media_id} medium={medium} large />
        ))}
      </Thumbs>
      {first_comment && (
        <>
          <Note>{texts.firstComment}</Note>
          <Words>{first_comment}</Words>
        </>
      )}
      {isDue && text && <CopyText text={text} />}
      {isDue &&
        shown.map(({ media_id, address, title: name }) => (
          <p key={media_id}>
            <a href={address} download={name}>
              {texts.download(name)}
            </a>
          </p>
        ))}
    </>
  );
}

function CopyText({ text }: { text: string }) {
  const texts = useMessages().marketingPage;
  const { copy } = usePlatform();
  const [worked, setWorked] = useState<boolean>();
  return (
    <Row>
      <Button quiet onPress={() => void copy(text).then(setWorked)}>
        {texts.copy}
      </Button>
      {worked !== undefined && <span role="status">{worked ? texts.copied : texts.notCopied}</span>}
    </Row>
  );
}

interface Doing extends About {
  readonly back: ReactNode;
  readonly onDone: () => void;
}

const FORMS: Readonly<Record<Deed, (doing: Doing) => ReactNode>> = {
  change: ChangeIt,
  ask: AskForIt,
  approve: ApproveIt,
  back: SendItBack,
  move: MoveIt,
  posted: PostedIt,
  cancel: CancelIt,
};

const idOf = ({ post_id, version }: Post) => ({ post_id, version });

function ChangeIt({ post, channel, back, onDone }: Doing) {
  const texts = useMessages().marketingPage;
  const { outcome } = useRead('/api/v1/marketing/networks');
  const networks = outcome?.type === 'ok' ? outcome.value.items : [];
  const network = networks.find((one) => one.network === channel?.network);
  const taken = network?.rules.kinds.map(({ kind }) => kind) ?? KINDS;
  // What the post is now can be picked, or the form would silently say something else.
  const kinds = KINDS.filter((kind) => kind === post.kind || taken.includes(kind));
  return (
    <ActForm
      path="/api/v1/marketing/posts/change"
      read={(typed) => ({
        ...idOf(post),
        kind: readKind(typed),
        body: readBody(typed),
        plan_id: typed.maybe('plan_id'),
      })}
      onDone={onDone}
      more={back}
    >
      {post.state === 'scheduled' && <Note>{texts.asksAgain}</Note>}
      <PostFields
        kinds={kinds}
        kind={post.kind}
        body={post.body}
        plan={post.plan_id ?? null}
        channels={channel === undefined ? [] : [channel]}
      />
    </ActForm>
  );
}

/** The time it has, or tomorrow at the same hour. */
function useUsual({ post, zone }: About): OnClock {
  const { now } = usePlatform();
  const tomorrow = new Date(now().getTime() + 24 * 60 * 60 * 1000);
  return onClock(zone, post.publish_at ?? tomorrow);
}

/** The next free time is there only where the channel has posting times. */
const nextFree = (channel: Channel | undefined): WhenChoice[] =>
  (channel?.posting_times.length ?? 0) > 0 ? ['next_free_time'] : [];

function AskForIt({ back, onDone, ...about }: Doing) {
  const texts = useMessages().marketingPage;
  const usual = useUsual(about);
  const { post, zone } = about;
  return (
    <ActForm
      path="/api/v1/marketing/posts/ask-approval"
      submit={texts.deeds.ask}
      read={(typed) => ({ ...idOf(post), when: readWhen(typed, zone, usual) })}
      onDone={onDone}
      more={back}
    >
      <WhenFields choices={[...nextFree(about.channel), 'at', 'open']} usual={usual} />
    </ActForm>
  );
}

function ApproveIt({ back, onDone, ...about }: Doing) {
  const texts = useMessages().marketingPage;
  const usual = useUsual(about);
  const { post, zone } = about;
  const inWords = useMoment(zone);
  const { now } = usePlatform();
  const isAhead = post.publish_at != null && new Date(post.publish_at) > now();
  const choices: readonly WhenChoice[] = [
    ...(isAhead ? (['asked'] as const) : []),
    ...nextFree(about.channel),
    'at',
  ];
  return (
    <ActForm
      path="/api/v1/marketing/posts/approve"
      submit={texts.deeds.approve}
      read={(typed) => ({ ...idOf(post), when: readWhen(typed, zone, usual) })}
      onDone={onDone}
      more={back}
    >
      {post.publish_at != null && <Note>{texts.askedFor(inWords(post.publish_at))}</Note>}
      <WhenFields choices={choices} usual={usual} />
    </ActForm>
  );
}

function MoveIt({ back, onDone, ...about }: Doing) {
  const texts = useMessages().marketingPage;
  const usual = useUsual(about);
  const { post, zone } = about;
  return (
    <ActForm
      path="/api/v1/marketing/posts/move"
      submit={texts.deeds.move}
      read={(typed) => ({
        ...idOf(post),
        when: readWhen(typed, zone, usual) ?? { type: 'next_free_time' },
      })}
      onDone={onDone}
      more={back}
    >
      <WhenFields choices={['at', ...nextFree(about.channel)]} usual={usual} />
    </ActForm>
  );
}

function SendItBack({ post, back, onDone }: Doing) {
  const texts = useMessages().marketingPage;
  return (
    <ActForm
      path="/api/v1/marketing/posts/send-back"
      submit={texts.deeds.back}
      read={(typed) => ({ ...idOf(post), note: typed.text('note') })}
      onDone={onDone}
      more={back}
    >
      <LongTextField name="note" label={texts.note} />
    </ActForm>
  );
}

function PostedIt({ post, back, onDone }: Doing) {
  const texts = useMessages().marketingPage;
  return (
    <ActForm
      path="/api/v1/marketing/posts/mark-posted"
      submit={texts.deeds.posted}
      read={(typed) => ({ ...idOf(post), link: typed.maybe('link') })}
      onDone={onDone}
      more={back}
    >
      <TextField name="link" label={texts.link} hint={texts.linkHint} />
    </ActForm>
  );
}

function CancelIt({ post, back, onDone }: Doing) {
  const texts = useMessages().marketingPage;
  return (
    <ActForm
      path="/api/v1/marketing/posts/cancel"
      submit={texts.deeds.cancel}
      read={() => idOf(post)}
      onDone={onDone}
      more={back}
    >
      <p>{texts.really}</p>
    </ActForm>
  );
}
