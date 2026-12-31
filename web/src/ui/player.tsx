import { useState } from 'react';
import style from './media.module.css';

/**
 * A video in the player of the service that keeps it. The address works for a while and is asked for
 * anew with each look at the page, so the first one stays, or the video would begin again.
 */
export function Player({ address, title }: { address: string; title: string }) {
  const [first] = useState(address);
  return (
    <iframe
      className={style['player']}
      src={first}
      title={title}
      allow="autoplay; encrypted-media; fullscreen; picture-in-picture"
      allowFullScreen
      referrerPolicy="strict-origin-when-cross-origin"
    />
  );
}
