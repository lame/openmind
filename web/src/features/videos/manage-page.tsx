import { Link } from '@tanstack/react-router';
import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { inLanguage } from '../../domain/copy.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { useAgainWhile } from '../../parts/again-while.ts';
import { useOwnLanguage } from '../../parts/company.ts';
import { useCopyLanguages } from '../../parts/copy-fields.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Badge, Item, List, Note, Onward, Page, Row, Section, Stack } from '../../ui/page.tsx';
import {
  AccessFields,
  CopyFields,
  needsOfCopy,
  People,
  readAccess,
  readCopy,
} from './access-fields.tsx';
import { AddVideo } from './add-video.tsx';
import { useCopyOf, useLength, Watch } from './watch.tsx';

type Video = Schemas['VideoInfo'];
type Office = Schemas['OfficeVideos'];

/** The studio's videos, for those who look after what it offers. */
export function ManageVideosPage() {
  const texts = useMessages().videosOfficePage;
  const reading = useRead('/api/v1/videos/office');
  const { outcome } = reading;
  const items = outcome?.type === 'ok' ? outcome.value.items : [];
  const onTheirWay = items.filter(({ state }) => ['uploading', 'processing'].includes(state));
  useAgainWhile(
    onTheirWay.length > 0,
    reading.again,
    onTheirWay.map(({ percent, state }) => `${state} ${String(percent)}`).join(),
  );
  return (
    <Page title={texts.title}>
      <Shown reading={reading}>
        {(office) => (
          <>
            {office.is_set_up ? <AddVideo /> : <NotSetUp />}
            <Section title={texts.all}>
              {office.items.length === 0 && <p>{texts.none}</p>}
              <List>
                {office.items.map((video) => (
                  <OneVideo key={video.video_id} video={video} />
                ))}
              </List>
              <Onward>
                <Link to="/videos">{texts.toClients}</Link>
              </Onward>
            </Section>
            <Usual usual={office.usual} />
            {office.is_set_up && <BringIn />}
          </>
        )}
      </Shown>
    </Page>
  );
}

function NotSetUp() {
  const texts = useMessages().videosOfficePage;
  return (
    <p>
      {texts.notSetUp} <Link to="/settings/variables">{texts.toVariables}</Link>
    </p>
  );
}

function OneVideo({ video }: { video: Video }) {
  const texts = useMessages().videosOfficePage;
  const { video_id, copy, state, percent, seconds } = video;
  const { title } = useCopyOf()(copy);
  const length = useLength()(seconds);
  const facts = [
    ...(state === 'processing' && percent > 0 ? [texts.percent(percent)] : []),
    ...(length === '' ? [] : [length]),
    useWho()(video),
  ];
  return (
    <Item
      actions={
        <>
          {state === 'ready' && <Watch videoId={video_id} title={title} />}
          <Change video={video} title={title} />
          <Remove videoId={video_id} title={title} />
        </>
      }
    >
      <strong>{title}</strong>{' '}
      {state !== 'ready' && (
        <Badge {...(state === 'failed' && { look: 'bad' })}>{texts.states[state]}</Badge>
      )}
      <Note>{facts.join(' · ')}</Note>
      {state === 'failed' && <Note>{texts.failedWhy}</Note>}
    </Item>
  );
}

/** Who may watch, in a few words. */
function useWho(): (video: Pick<Video, 'access' | 'people'>) => string {
  const texts = useMessages().videosOfficePage;
  const productName = useProductName();
  return ({ access, people }) => {
    if (access.access === 'everyone') {
      return texts.access.everyone;
    }
    const names = access.product_ids.map(productName);
    const all = [...names, ...(people.length === 0 ? [] : [texts.withPeople(people.length)])];
    return all.length === 0 ? texts.nobody : all.join(', ');
  };
}

function useProductName(): (id: string) => string {
  const { outcome } = useRead('/api/v1/products/office');
  const language = useLanguage();
  const own = useOwnLanguage();
  const products = outcome?.type === 'ok' ? outcome.value.items : [];
  return (id) => {
    const product = products.find(({ product_id }) => product_id === id);
    return inLanguage(product?.copy ?? {}, language, own)?.name ?? '…';
  };
}

function Change({ video, title }: { video: Video; title: string }) {
  const texts = useMessages().videosOfficePage;
  return (
    <OpenForm label={texts.change} said={`${texts.change}: ${title}`} title={title}>
      {(close, cancel) => <ChangeForm video={video} onDone={close} cancel={cancel} />}
    </OpenForm>
  );
}

function ChangeForm({
  video,
  onDone,
  cancel,
}: {
  video: Video;
  onDone: () => void;
  cancel: ReactNode;
}) {
  const { video_id, copy, access, version } = video;
  const languages = useCopyLanguages(copy);
  const [people, setPeople] = useState(video.people);
  const [isForAll, setIsForAll] = useState(access.access === 'everyone');
  return (
    <Stack>
      {/* Above the button that saves them. It cannot stand inside of the form. */}
      {!isForAll && <People people={people} onChange={setPeople} />}
      <ActForm
        path="/api/v1/videos/change"
        version={version}
        needs={needsOfCopy(languages)}
        read={(typed, seen) => ({
          video_id,
          copy: readCopy(typed, languages),
          access: readAccess(typed, people),
          version: seen,
        })}
        onDone={onDone}
        more={cancel}
      >
        <CopyFields languages={languages} now={copy} />
        <AccessFields
          now={access}
          onPick={(picked) => {
            setIsForAll(picked === 'everyone');
          }}
        />
      </ActForm>
    </Stack>
  );
}

function Remove({ videoId, title }: { videoId: string; title: string }) {
  const messages = useMessages();
  return (
    <OpenForm label={messages.remove} said={`${messages.remove}: ${title}`} title={title}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/videos/remove"
          submit={messages.remove}
          read={() => ({ video_id: videoId })}
          onDone={close}
          more={cancel}
        >
          <p>{messages.videosOfficePage.removeWhy}</p>
        </ActForm>
      )}
    </OpenForm>
  );
}

function Usual({ usual }: { usual: Office['usual'] }) {
  const texts = useMessages().videosOfficePage;
  const who = useWho();
  return (
    <Section title={texts.usual}>
      <p>{texts.usualWhy}</p>
      <p>{who({ access: usual, people: [] })}</p>
      <OpenForm label={texts.changeUsual}>
        {(close, cancel) => (
          <ActForm
            path="/api/v1/videos/usual"
            read={(typed) => {
              const { access, product_ids } = readAccess(typed);
              return { access, product_ids };
            }}
            onDone={close}
            more={cancel}
          >
            <AccessFields now={usual} />
          </ActForm>
        )}
      </OpenForm>
    </Section>
  );
}

function BringIn() {
  const texts = useMessages().videosOfficePage;
  const [count, setCount] = useState<number>();
  return (
    <Section title={texts.bringIn}>
      <p>{texts.bringInWhy}</p>
      <Row>
        <ActButton
          path="/api/v1/videos/bring-in"
          input={{}}
          onDone={(done) => {
            setCount(done.count);
          }}
        >
          {texts.bringIn}
        </ActButton>
        <span role="status">{count !== undefined && texts.broughtIn(count)}</span>
      </Row>
    </Section>
  );
}
