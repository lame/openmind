import { useMessages } from '../i18n/context.ts';
import style from './favorites-room.module.css';

/** Keeps the place of the favorites until they are there, so that nothing under them jumps. */
export function FavoritesRoom() {
  return (
    <p role="status" className={style['room']}>
      {useMessages().loading}
    </p>
  );
}
