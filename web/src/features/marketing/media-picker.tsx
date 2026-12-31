import { useState } from 'react';
import { useWrongIn } from '../../parts/form.tsx';
import { PickThumb, Thumbs } from '../../ui/media.tsx';
import { Alert, Note } from '../../ui/page.tsx';
import type { Media } from './facts.ts';
import { FindMedia } from './find-media.tsx';

/** Picks pictures and clips, in the order they are picked. */
export function MediaPicker({
  name,
  label,
  empty,
  media,
  picked,
  onPick,
}: {
  /** The name the form sends them by. */
  name: string;
  label: string;
  /** What it says when there is nothing to pick. */
  empty: string;
  /** Which ones it offers. Missing until they are known. */
  media: readonly Media[] | undefined;
  /** Their ids, in the order they were picked. */
  picked: readonly string[];
  onPick: (picked: readonly string[]) => void;
}) {
  const wrong = useWrongIn(name);
  // One that is picked and then not stays too, or the button would vanish under the finger.
  const [touched, setTouched] = useState(picked);
  return (
    <div role="group" aria-label={label}>
      <Note>{media?.length === 0 ? empty : label}</Note>
      {wrong !== undefined && <Alert>{wrong}</Alert>}
      <FindMedia media={media ?? []} isKept={({ media_id }) => touched.includes(media_id)}>
        {(found) => (
          <Thumbs>
            {found.map((medium) => {
              const id = medium.media_id;
              const place = picked.indexOf(id) + 1;
              return (
                <PickThumb
                  key={id}
                  medium={medium}
                  place={place === 0 ? undefined : place}
                  onPress={() => {
                    setTouched([...touched, id]);
                    onPick(place === 0 ? [...picked, id] : picked.filter((one) => one !== id));
                  }}
                />
              );
            })}
          </Thumbs>
        )}
      </FindMedia>
      {picked.map((id) => (
        <input key={id} type="hidden" name={name} value={id} />
      ))}
    </div>
  );
}
