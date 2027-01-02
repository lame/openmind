import type { ReactNode } from 'react';
import type { Schemas } from '../api/client.ts';
import { useRead } from '../api/hooks.ts';
import { useMessages } from '../i18n/context.ts';
import { Select } from '../ui/field.tsx';
import { can, type Permission, useMe } from './me.ts';
import { Shown } from './shown.tsx';

export type Studio = Schemas['StudioInfo'] & {
  readonly rooms: readonly Schemas['RoomInfo'][];
};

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
  const me = useMe();
  return (
    <Shown reading={useRead('/api/v1/places')}>
      {({ items }) => {
        const own = items
          .filter(({ state }) => state !== 'closed')
          .map(({ studio, rooms }) => ({ ...studio, rooms }))
          .filter(({ studio_id }) => can(me, 'schedule.view', studio_id));
        return (
          <OneOf studios={own} chosen={chosen} onPick={onPick}>
            {children}
          </OneOf>
        );
      }}
    </Shown>
  );
}

/**
 * One of the studios where the reader may do any of these things, and a way to the others. Without a
 * choice, one where they may do the first of them.
 */
export function OpenStudio({
  chosen,
  may,
  alsoClosed = false,
  onPick,
  children,
}: {
  chosen: string | undefined;
  may: readonly [Permission, ...Permission[]];
  /** What was done in one that has closed can still be looked at. */
  alsoClosed?: boolean;
  onPick: (studio: string) => void;
  children: (studio: Schemas['StudioInfo']) => ReactNode;
}) {
  const texts = useMessages().salesPage;
  const me = useMe();
  return (
    <Shown reading={useRead('/api/v1/places')}>
      {({ items }) => {
        const own = items
          .filter(({ state }) => alsoClosed || state !== 'closed')
          .map(({ studio }) => studio)
          .filter(({ studio_id }) => may.some((one) => can(me, one, studio_id)));
        const usual = own.find(({ studio_id }) => can(me, may[0], studio_id))?.studio_id;
        return own.length === 0 ? (
          <p>{texts.noStudio}</p>
        ) : (
          <OneOf studios={own} chosen={chosen ?? usual} onPick={onPick}>
            {children}
          </OneOf>
        );
      }}
    </Shown>
  );
}

/** One of these, and a way to the others. Nothing if there are none. */
export function OneOf<One extends { readonly studio_id: string; readonly name: string }>({
  studios,
  chosen,
  onPick,
  children,
}: {
  studios: readonly One[];
  chosen: string | undefined;
  onPick: (studio: string) => void;
  children: (studio: One) => ReactNode;
}) {
  const texts = useMessages().schedulePage;
  const studio = studios.find(({ studio_id }) => studio_id === chosen) ?? studios[0];
  return studio === undefined ? null : (
    <>
      {studios.length > 1 && (
        <Select
          key={studio.studio_id}
          name="studio"
          label={texts.studio}
          value={studio.studio_id}
          choices={studios.map((one) => [one.studio_id, one.name])}
          onPick={onPick}
        />
      )}
      {children(studio)}
    </>
  );
}
