import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { inLanguage } from '../../domain/copy.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { OpenForm } from '../../parts/act.tsx';
import { useOwnLanguage } from '../../parts/company.ts';
import { Shown } from '../../parts/shown.tsx';
import { Player } from '../../ui/player.tsx';
import { Row, Stack } from '../../ui/page.tsx';

type Copy = Schemas['VideoCopy'];

/** The words of a video in the reader's language. */
export function useCopyOf(): (copy: Readonly<Record<string, Copy>>) => Copy {
  const language = useLanguage();
  const own = useOwnLanguage();
  return (copy) => inLanguage(copy, language, own) ?? { title: '…', description: '' };
}

/** Such as "12 minutes". Nothing until it is known. */
export function useLength(): (seconds: number | null | undefined) => string {
  const texts = useMessages().videosPage;
  return (seconds) => (seconds == null ? '' : texts.minutes(Math.max(1, Math.round(seconds / 60))));
}

/** The player comes only when someone asks for it. Until then the page loads nothing from outside. */
export function Watch({ videoId, title }: { videoId: string; title: string }) {
  const texts = useMessages().videosPage;
  return (
    <OpenForm label={texts.watch} said={`${texts.watch}: ${title}`} title={title} isShow>
      {(_, close) => (
        <Stack>
          <Opened videoId={videoId} title={title} />
          <Row>{close}</Row>
        </Stack>
      )}
    </OpenForm>
  );
}

function Opened({ videoId, title }: { videoId: string; title: string }) {
  return (
    <Shown reading={useRead('/api/v1/videos/watch', { video_id: videoId })}>
      {({ url }) => <Player address={url} title={title} />}
    </Shown>
  );
}
