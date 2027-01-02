import {
  type Dispatch,
  type RefObject,
  type SetStateAction,
  useEffect,
  useRef,
  useState,
} from 'react';
import { type PaperOf, useSendScan } from '../api/hooks.ts';
import { useMessages } from '../i18n/context.ts';
import { type Platform, usePlatform } from '../platform/platform.ts';
import { FileInput } from '../ui/field.tsx';
import { Alert, Button, Item, List, Note, Row, Stack } from '../ui/page.tsx';
import { ActButton, OpenForm } from './act.tsx';
import { useCamera, useIsOpen } from './camera.ts';
import { Failed } from './form.tsx';
import style from './scan-paper.module.css';

/** The most that all pages together may weigh. */
const MOST_BYTES = 10 * 1024 * 1024;
/** The most that one form may have. */
const MOST_PAGES = 30;

interface Added {
  readonly blob: Blob;
  /** Only for a PDF, which is kept as it is. */
  readonly name: string | null;
}

interface Page extends Added {
  readonly key: number;
}

interface DialogFacts {
  readonly studio: string;
  readonly title: string;
  readonly paper: PaperOf;
  readonly has: number;
  readonly pages: readonly Page[];
  readonly setPages: Dispatch<SetStateAction<readonly Page[]>>;
  readonly close: () => void;
}

/** A button that opens the dialog to scan a form that was signed on paper. */
export function ScanPaper({
  studio,
  title,
  who,
  paper,
  has = 0,
}: {
  studio: string;
  /** What the form is called. */
  title: string;
  /** Who signed it. Beside a pile of papers, the wrong person may still be open. */
  who: string;
  paper: PaperOf;
  /** How many pages are kept already. */
  has?: number;
}) {
  const texts = useMessages().scanPage;
  const [pages, setPages] = useState<readonly Page[]>([]);
  const label = has > 0 ? texts.add : texts.scan;
  return (
    <OpenForm
      label={label}
      said={`${label}: ${title}`}
      title={`${label}: ${title}, ${who}`}
      isHeld={pages.length > 0}
      onClose={() => {
        setPages([]);
      }}
    >
      {(close) => (
        <ScanDialog
          studio={studio}
          title={title}
          paper={paper}
          has={has}
          pages={pages}
          setPages={setPages}
          close={close}
        />
      )}
    </OpenForm>
  );
}

const addedFromFile = async (page: Platform['page'], file: File): Promise<Added | null> => {
  if (file.size === 0) {
    return null;
  }
  if (
    file.type === 'application/pdf' ||
    (file.type === '' && file.name.toLowerCase().endsWith('.pdf'))
  ) {
    return { blob: file, name: file.name };
  }
  const blob = await page(file);
  return blob === null || blob.size === 0 ? null : { blob, name: null };
};

function usePaperReading(
  page: Platform['page'],
  setPages: Dispatch<SetStateAction<readonly Page[]>>,
) {
  const isOpen = useIsOpen();
  const [unread, setUnread] = useState(false);
  const [reading, setReading] = useState(0);
  const chain = useRef(Promise.resolve());
  const nextKey = useRef(0);
  // A second tap on take while one is being taken does nothing.
  const isTaking = useRef(false);

  const startReading = () => {
    setUnread(false);
    setReading((count) => count + 1);
  };

  const stopReading = () => {
    if (isOpen.current) {
      setReading((count) => count - 1);
    }
  };

  const enqueue = (work: () => Promise<void>) => {
    // One after another, so that pages keep the order they were picked in.
    chain.current = chain.current.then(work).catch(() => undefined);
  };

  const add = (added: Added) => {
    const key = nextKey.current;
    nextKey.current += 1;
    setPages((before) => [...before, { key, ...added }]);
  };

  const addFiles = (files: readonly File[]) => {
    if (files.length === 0) {
      return;
    }
    startReading();
    enqueue(async () => {
      try {
        const added: Added[] = [];
        for (const file of files) {
          const one = await addedFromFile(page, file);
          if (one !== null) {
            added.push(one);
          }
        }
        if (isOpen.current) {
          for (const one of added) {
            add(one);
          }
          setUnread(added.length < files.length);
        }
      } finally {
        stopReading();
      }
    });
  };

  const take = (place: HTMLVideoElement) => {
    if (isTaking.current) {
      return;
    }
    isTaking.current = true;
    startReading();
    // What the camera shows at the press, even while earlier pages are still being read.
    const picture = page(place);
    enqueue(async () => {
      try {
        const blob = await picture;
        const added = blob !== null && blob.size > 0 ? { blob, name: null } : null;
        if (isOpen.current) {
          if (added !== null) {
            add(added);
          }
          setUnread(added === null);
        }
      } finally {
        isTaking.current = false;
        stopReading();
      }
    });
  };

  return { unread, isReading: reading > 0, addFiles, take };
}

function ScanDialog({ studio, title, paper, has, pages, setPages, close }: DialogFacts) {
  const messages = useMessages();
  const texts = messages.scanPage;
  const { page } = usePlatform();
  const { view, works } = useCamera('environment', 'paper');
  const { unread, isReading, addFiles, take } = usePaperReading(page, setPages);
  const { send, busy, failure } = useSendScan(studio, paper);
  const isOpen = useIsOpen();
  // Two quick taps on Keep are one upload.
  const isSending = useRef(false);

  const sendAll = async () => {
    if (isSending.current) {
      return;
    }
    isSending.current = true;
    if ((await send(pages.map(({ blob }) => blob))) && isOpen.current) {
      close();
    }
    isSending.current = false;
  };

  const total = pages.reduce((sum, { blob }) => sum + blob.size, 0);
  const isTooLarge = total > MOST_BYTES;
  const isTooMany = has + pages.length > MOST_PAGES;
  return (
    <Stack>
      <div inert={busy}>
        <Stack>
          <ScanCamera works={works} view={view} title={title} onTake={take} />
          <FileInput
            name="pages"
            label={texts.file}
            accept="image/*,application/pdf"
            onPickAll={addFiles}
          />
          {pages.length > 0 && <PageList pages={pages} title={title} setPages={setPages} />}
        </Stack>
      </div>
      {unread && <Alert>{texts.unread}</Alert>}
      <div role="status">{pages.length > 0 ? texts.pages(pages.length) : ''}</div>
      {isTooLarge && <Alert>{texts.tooLarge}</Alert>}
      {isTooMany && <Alert>{texts.tooMany}</Alert>}
      <Failed failure={failure} />
      <ScanActions
        pages={pages}
        title={title}
        studio={studio}
        paper={paper}
        busy={busy}
        isReading={isReading}
        isTooLarge={isTooLarge}
        isTooMany={isTooMany}
        onSend={() => {
          void sendAll();
        }}
        close={close}
      />
    </Stack>
  );
}

function ScanActions({
  pages,
  title,
  studio,
  paper,
  busy,
  isReading,
  isTooLarge,
  isTooMany,
  onSend,
  close,
}: {
  pages: readonly Page[];
  title: string;
  studio: string;
  paper: PaperOf;
  busy: boolean;
  isReading: boolean;
  isTooLarge: boolean;
  isTooMany: boolean;
  onSend: () => void;
  close: () => void;
}) {
  const messages = useMessages();
  const texts = messages.scanPage;
  const keep = texts.keep(pages.length);
  return (
    <Row>
      {pages.length > 0 && (
        <Button
          busy={busy || isReading}
          off={isTooLarge || isTooMany}
          said={`${keep}: ${title}`}
          onPress={onSend}
        >
          {keep}
        </Button>
      )}
      {/* With pages it would throw them away. */}
      {'form_id' in paper && pages.length === 0 && (
        <ActButton
          path="/api/v1/people/forms/on-paper"
          input={{
            studio_id: studio,
            person_id: paper.person_id,
            form_id: paper.form_id,
            edition: paper.edition,
          }}
          said={`${texts.later}: ${title}`}
          onDone={close}
        >
          {texts.later}
        </ActButton>
      )}
      <Button quiet said={`${messages.cancel}: ${title}`} onPress={close}>
        {messages.cancel}
      </Button>
    </Row>
  );
}

function ScanCamera({
  works,
  view,
  title,
  onTake,
}: {
  works: boolean | undefined;
  view: RefObject<HTMLVideoElement | null>;
  title: string;
  onTake: (place: HTMLVideoElement) => void;
}) {
  const texts = useMessages().scanPage;
  return (
    <>
      {works === false ? (
        <Note>{texts.noCamera}</Note>
      ) : (
        <video ref={view} className={style['view']} aria-label={texts.view} muted playsInline />
      )}
      {works === true && (
        <Button
          quiet
          said={`${texts.take}: ${title}`}
          onPress={() => {
            if (view.current !== null) {
              onTake(view.current);
            }
          }}
        >
          {texts.take}
        </Button>
      )}
    </>
  );
}

function PageList({
  pages,
  title,
  setPages,
}: {
  pages: readonly Page[];
  title: string;
  setPages: Dispatch<SetStateAction<readonly Page[]>>;
}) {
  return (
    <List>
      {pages.map((page, index) => (
        <PageItem
          key={page.key}
          page={page}
          number={index + 1}
          title={title}
          onTakeOut={() => {
            setPages((before) => before.filter((one) => one.key !== page.key));
          }}
        />
      ))}
    </List>
  );
}

function PageItem({
  page,
  number,
  title,
  onTakeOut,
}: {
  page: Page;
  number: number;
  title: string;
  onTakeOut: () => void;
}) {
  const texts = useMessages().scanPage;
  const said = texts.page(number);
  return (
    <Item
      actions={
        <Button quiet said={`${texts.takeOut}: ${said}, ${title}`} onPress={onTakeOut}>
          {texts.takeOut}
        </Button>
      }
    >
      {page.name === null && <PagePicture blob={page.blob} />}
      <div>{said}</div>
      {page.name !== null && <div className={style['name']}>{page.name}</div>}
    </Item>
  );
}

function PagePicture({ blob }: { blob: Blob }) {
  const { sketch } = usePlatform();
  const place = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const canvas = place.current;
    if (canvas !== null) {
      void sketch(canvas, blob);
    }
  }, [sketch, blob]);
  return <canvas ref={place} className={style['mark']} aria-hidden="true" />;
}
