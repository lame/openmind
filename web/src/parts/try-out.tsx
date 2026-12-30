import { useMessages } from '../i18n/context.ts';
import style from './try-out.module.css';

/** On every page of a try-out studio, so that nobody takes it for a real one. */
export function TryOut() {
  const { name, nothingReal } = useMessages().tryOut;
  return (
    <p className={style['label']}>
      <strong>{name}</strong> {nothingReal}
    </p>
  );
}
