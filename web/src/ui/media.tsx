import type { ReactNode } from 'react';
import style from './media.module.css';

export interface Medium {
  readonly media_id: string;
  readonly title: string;
  readonly alt_text: string;
  readonly address: string;
  /** Of a small copy, for where it is shown small. */
  readonly small_address?: string | null;
  /** Such as `video/mp4`. */
  readonly media_type: string;
}

/** A picture, or a video that plays when it is large. */
export function Thumb({ medium, large = false }: { medium: Medium; large?: boolean }) {
  const { address, small_address, alt_text, title, media_type } = medium;
  const look = style[large ? 'large' : 'small'];
  const name = alt_text || title;
  return media_type.startsWith('video/') ? (
    <video
      className={look}
      src={address}
      aria-label={name}
      preload="metadata"
      controls={large}
      muted
      playsInline
    />
  ) : (
    <img
      className={look}
      src={large ? address : (small_address ?? address)}
      alt={name}
      loading="lazy"
    />
  );
}

export function Thumbs({ children }: { children: ReactNode }) {
  return <div className={style['grid']}>{children}</div>;
}

/** Can be picked. The number is its place among the picked ones. */
export function PickThumb({
  medium,
  place,
  onPress,
}: {
  medium: Medium;
  /** From 1. Missing while it is not picked. */
  place: number | undefined;
  onPress: () => void;
}) {
  return (
    <button
      type="button"
      className={style['pick']}
      aria-pressed={place !== undefined}
      aria-label={place === undefined ? medium.title : `${medium.title}, ${String(place)}`}
      onClick={onPress}
    >
      <Thumb medium={medium} />
      {place !== undefined && <span className={style['place']}>{place}</span>}
    </button>
  );
}

/** Text with its own line breaks. */
export function Words({ children }: { children: string }) {
  return <p className={style['words']}>{children}</p>;
}
