import { useMessages } from '../i18n/context.ts';
import style from './marks.module.css';

/** Few places are left. */
export function FewLeft({ places }: { places: number }) {
  const texts = useMessages().calendarPage;
  return <strong className={style['mark']}>{texts.left(places)}</strong>;
}

/** Somebody is waiting for a place. */
export function Waiting({ people }: { people: number }) {
  const texts = useMessages().deskPage;
  return <strong className={style['mark']}>{texts.waiting(people)}</strong>;
}

/** Only the staff see it for now. */
export function DraftMark() {
  const texts = useMessages().schedulePage;
  return <strong className={style['mark']}>{texts.states.draft}</strong>;
}
