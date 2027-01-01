import { useEffect, useState } from 'react';
import { useSendVideo } from '../../api/hooks.ts';
import { begunBefore } from '../../api/send-video.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { useCopyLanguages } from '../../parts/copy-fields.tsx';
import { FileField, Form } from '../../parts/form.tsx';
import { found, useRules } from '../../parts/use-rules.ts';
import { usePlatform } from '../../platform/platform.ts';
import { Alert, Button, Dialog, Note } from '../../ui/page.tsx';
import { CopyFields, needsOfCopy, readCopy } from './access-fields.tsx';

/** The most that the service takes. */
const MOST_BYTES = 30_000_000_000;

export function AddVideo() {
  const texts = useMessages().videosOfficePage;
  const [isOpen, setIsOpen] = useState(false);
  const [hasCome, setHasCome] = useState(false);
  return (
    <>
      <Button
        onPress={() => {
          setHasCome(false);
          setIsOpen(true);
        }}
      >
        {texts.add}
      </Button>
      <p role="status">{hasCome && texts.arrived}</p>
      {isOpen && (
        <SendIt
          onDone={(came) => {
            setHasCome(came);
            setIsOpen(false);
          }}
        />
      )}
    </>
  );
}

type Copy = ReturnType<typeof readCopy>;

/** The file that was picked, and its way to the service. */
function useOneVideo() {
  const { lasting, lengthOf, now, holdPage } = usePlatform();
  const { send, sent, busy, failure } = useSendVideo({ lasting, lengthOf, now });
  const [file, setFile] = useState<File>();
  // A closed page stops it, so the browser asks first.
  useEffect(() => (busy ? holdPage() : undefined), [busy, holdPage]);
  return {
    file,
    setFile,
    isTooLarge: (file?.size ?? 0) > MOST_BYTES,
    /** Part of it is there from an earlier try. */
    goesOn: file !== undefined && begunBefore(file, { lasting, now }) !== undefined,
    send: (copy: Copy) => (file === undefined ? Promise.resolve(false) : send({ file, copy })),
    sent,
    busy,
    failure,
  };
}

function SendIt({ onDone }: { onDone: (hasCome: boolean) => void }) {
  const messages = useMessages();
  const texts = messages.videosOfficePage;
  const { file, setFile, isTooLarge, goesOn, send, sent, busy, failure } = useOneVideo();
  const languages = useCopyLanguages({});
  const needs = goesOn ? () => [] : needsOfCopy(languages);
  const byRules = useRules('/api/v1/videos/start', (typed) => ({
    copy: readCopy(typed, languages),
  }));
  const start = async (typed: Typed) => {
    if (await send(readCopy(typed, languages))) {
      onDone(true);
    }
  };
  // It stays open while something is on its way, or nobody would hear how it went.
  const leave = () => {
    if (!busy) {
      onDone(false);
    }
  };
  const isLost = failure?.type === 'offline';
  return (
    <Dialog title={texts.add} onClose={leave}>
      <Form
        acting={{ busy, failure: isLost ? undefined : failure }}
        submit={texts.send}
        needs={(typed) => ['file', ...needs(typed)]}
        check={(typed) => [
          ...(file === undefined ? [found('file', 'missing')] : []),
          ...(isTooLarge ? [found('file', 'wrong_form', messages.problems.too_large)] : []),
          ...needs(typed)
            .filter((name) => typed.text(name) === '')
            .map((name) => found(name, 'missing')),
          ...(goesOn ? [] : byRules(typed)),
        ]}
        onSend={(typed) => void start(typed)}
        more={
          !busy && (
            <Button quiet onPress={leave}>
              {messages.cancel}
            </Button>
          )
        }
      >
        <FileField
          name="file"
          label={texts.file}
          hint={texts.fileHint}
          accept="video/*,.mkv,.mov"
          onPick={setFile}
        />
        {goesOn ? <Note>{texts.goesOn}</Note> : <CopyFields languages={languages} />}
        <OnItsWay sent={sent} isLost={isLost} />
      </Form>
    </Dialog>
  );
}

function OnItsWay({ sent, isLost }: { sent: number | null; isLost: boolean }) {
  const texts = useMessages().videosOfficePage;
  if (sent === null) {
    return isLost ? <Alert>{texts.stopped}</Alert> : null;
  }
  return (
    <div>
      <progress value={sent} aria-label={texts.sending} /> {texts.sent(Math.floor(sent * 100))}
    </div>
  );
}
