import { useState } from 'react';
import { useMessages } from '../../i18n/context.ts';
import { Alert, Note } from '../../ui/page.tsx';
import { type Media, useMedia } from './facts.ts';
import { MediaPicker } from './media-picker.tsx';

/** The most that one email may show. The server has the same limit. */
const MOST = 5;

/** Those of the ids that the page knows, in their order. A removed one is left out. */
export function useShownPictures(ids: readonly string[]): readonly Media[] {
  const media = useMedia();
  if (media === undefined) {
    return [];
  }
  return ids.flatMap((id) => media.filter((one) => one.media_id === id));
}

export interface PictureLack {
  readonly key: string;
  readonly said: string;
}

/** What keeps a picture from being shown in an email, in words. Nothing until the media are known. */
export function usePictureLacks(ids: readonly string[]): readonly PictureLack[] {
  const texts = useMessages().emailsPage;
  const media = useMedia();
  if (media === undefined) {
    return [];
  }
  return ids.flatMap((id) => {
    const medium = media.find((one) => one.media_id === id);
    if (medium === undefined) {
      return [];
    }
    const said: PictureLack[] = [];
    if (medium.alt_text === '') {
      said.push({ key: `${id}:description`, said: texts.lacksDescription(medium.title) });
    }
    if (medium.people === 'not_asked_yet') {
      said.push({ key: `${id}:people`, said: texts.peopleNotKnown(medium.title) });
    }
    return said;
  });
}

/** Notes or alerts for each picture that keeps an email from going out. */
export function PictureLacks({
  lacks,
  isNote = false,
}: {
  lacks: readonly PictureLack[];
  isNote?: boolean;
}) {
  return lacks.map(({ key, said }) =>
    isNote ? <Note key={key}>{said}</Note> : <Alert key={key}>{said}</Alert>,
  );
}

/** The pictures of an email, in the order they were picked. */
export function EmailPictures({ pictures }: { pictures: readonly string[] }) {
  const { emailsPage, marketingPage } = useMessages();
  const media = useMedia();
  const [picked, setPicked] = useState(pictures);
  const offered =
    media === undefined
      ? undefined
      : media.filter((one) => one.media_type.startsWith('image/') && one.fits_email);
  const hasTooLarge = media?.some((one) => one.media_type.startsWith('image/') && !one.fits_email);
  const lacks = usePictureLacks(picked);
  const pick = (next: readonly string[]) => {
    setPicked(next.slice(0, MOST));
  };
  return (
    <>
      <MediaPicker
        name="pictures"
        label={emailsPage.pictures}
        empty={marketingPage.noPictures}
        media={offered}
        picked={picked}
        onPick={pick}
      />
      {picked.length >= MOST && <Note>{emailsPage.mostPictures}</Note>}
      {hasTooLarge === true && <Note>{emailsPage.tooLarge}</Note>}
      <PictureLacks lacks={lacks} isNote />
    </>
  );
}
