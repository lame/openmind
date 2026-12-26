import { type ReactNode, useState } from 'react';
import style from './look.module.css';
import type { Medium } from './media.tsx';

/** Opens in place. What is inside is only made, and its pictures loaded, once it is open. */
export function Opens({ title, children }: { title: string; children: () => ReactNode }) {
  const [isOpen, setOpen] = useState(false);
  return (
    <details
      className={style['open']}
      onToggle={(event) => {
        setOpen(event.currentTarget.open);
      }}
    >
      <summary>{title}</summary>
      {isOpen && children()}
    </details>
  );
}

export function Looks({ children }: { children: ReactNode }) {
  return <div className={style['row']}>{children}</div>;
}

export interface Shown {
  readonly medium: Medium;
  /** For a height of 100. */
  readonly width: number;
  /** It fills the frame, so its edges are cut. If not, it is whole, with bars beside it. */
  readonly fills: boolean;
  /** Its frame is a dark screen, which shows where the picture does not reach. */
  readonly hasBars: boolean;
}

interface Said {
  title: string;
  text: string;
  /** The word to tap for the rest. Missing when all of it shows. */
  more: string | undefined;
}

/** One post as people who scroll by see it. `children`: what to know about it. */
export function PostCard({
  name,
  picture,
  title,
  text,
  more,
  isScreen,
  children,
}: {
  name: string;
  picture: Shown | undefined;
  /** The words lie over the picture. */
  isScreen: boolean;
  children: ReactNode;
} & Said) {
  return (
    <figure className={style['post']} aria-label={name}>
      <div
        className={`${style['card'] ?? ''} ${isScreen && picture ? (style['screen'] ?? '') : ''}`}
      >
        <p className={style['name']}>{name}</p>
        {picture && <Framed {...picture} />}
        <Words title={title} text={text} more={more} />
      </div>
      {children}
    </figure>
  );
}

function Words({ title, text, more }: Said) {
  if (title === '' && text === '' && more === undefined) {
    return null;
  }
  return (
    <p className={`${style['words'] ?? ''} ${style['over'] ?? ''}`}>
      {title && <strong>{title} </strong>}
      {text}
      {more !== undefined && <span className={style['more']}>… {more}</span>}
    </p>
  );
}

function Framed({ medium, width, fills, hasBars }: Shown) {
  const { address, alt_text, title, media_type } = medium;
  const look = [style['frame'], fills && style['cut'], hasBars && style['bars']]
    .filter(Boolean)
    .join(' ');
  const name = alt_text || title;
  const shape = { aspectRatio: `${String(width)} / 100` };
  return media_type.startsWith('video/') ? (
    <video
      className={look}
      style={shape}
      src={address}
      aria-label={name}
      preload="metadata"
      muted
      playsInline
    />
  ) : (
    <img className={look} style={shape} src={address} alt={name} />
  );
}
