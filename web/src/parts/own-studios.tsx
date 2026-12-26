import type { ReactNode } from 'react';
import type { Schemas } from '../api/client.ts';
import { useRead } from '../api/hooks.ts';
import { useMessages } from '../i18n/context.ts';
import { Select } from '../ui/field.tsx';
import { can, useMe } from './me.ts';
import { Shown } from './shown.tsx';

export type Studio = Schemas['StudioInfo'] & { readonly rooms: readonly Schemas['RoomInfo'][] };

/** One of the studios where the reader works, and a way to the others. */
export function OwnStudio({
  chosen,
  onPick,
  children,
}: {
  chosen: string | undefined;
  onPick: (studio: string) => void;
  children: (studio: Studio) => ReactNode;
}) {
  const texts = useMessages().schedulePage;
  const me = useMe();
  return (
    <Shown reading={useRead('/api/v1/places')}>
      {({ items }) => {
        const own = items
          .filter(({ state }) => state !== 'closed')
          .map(({ studio, rooms }) => ({ ...studio, rooms }))
          .filter(({ studio_id }) => can(me, 'schedule.view', studio_id));
        const studio = own.find(({ studio_id }) => studio_id === chosen) ?? own[0];
        return studio === undefined ? null : (
          <>
            {own.length > 1 && (
              <Select
                key={studio.studio_id}
                name="studio"
                label={texts.studio}
                value={studio.studio_id}
                choices={own.map((one) => [one.studio_id, one.name])}
                onPick={onPick}
              />
            )}
            {children(studio)}
          </>
        );
      }}
    </Shown>
  );
}
