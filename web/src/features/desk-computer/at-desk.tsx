import { Link } from '@tanstack/react-router';
import { useContext, useEffect, useRef } from 'react';
import { Confirmation, useRead } from '../../api/hooks.ts';
import { hereText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton } from '../../parts/act.tsx';
import type { Me } from '../../parts/me.ts';
import { usePlatform } from '../../platform/platform.ts';
import { Button } from '../../ui/page.tsx';
import style from './at-desk.module.css';

interface Facts {
  readonly me: Me;
  readonly desk: NonNullable<Me['desk']>;
}

/** Who is at the desk, and how they open what is closed there. */
export function AtDesk({ me, desk }: Facts) {
  const messages = useMessages();
  const texts = messages.deskComputersPage;
  const language = useLanguage();
  const confirm = useContext(Confirmation);
  useClosing(desk.full_until);
  return (
    <section aria-label={desk.computer} className={style['facts']}>
      <span className={style['who']}>{texts.atIt(me.given_name, desk.computer)}</span>
      {desk.full_until != null && (
        <span>{texts.openUntil(hereText(desk.full_until, language))}</span>
      )}
      {!me.has_desk_pin && desk.full && <Link to="/account">{texts.setPin}</Link>}
      {!desk.full && (
        // The list that it may stand in closes, and the keyboard comes back to its button.
        <span data-leaves>
          <Button quiet onPress={() => void confirm('strong')}>
            {messages.openAll}
          </Button>
        </span>
      )}
    </section>
  );
}

/** The way out, one press away on every page. */
export function Lock() {
  const { lock } = useMessages().deskComputersPage;
  return (
    <div className={style['lock']}>
      <ActButton path="/api/v1/auth/sign-out" input={{}}>
        {lock}
      </ActButton>
    </div>
  );
}

/** Both in a line of their own, for whoever has no menu of the staff. */
export function DeskLine(facts: Facts) {
  return (
    <div className={style['strip']}>
      <AtDesk {...facts} />
      <Lock />
    </div>
  );
}

/** Reads anew what they may do, once the time after their second step is over. */
function useClosing(until: string | null | undefined): void {
  const { again } = useRead('/api/v1/me');
  const { now } = usePlatform();
  const latest = useRef(again);
  useEffect(() => {
    latest.current = again;
  });
  useEffect(() => {
    if (until == null) {
      return;
    }
    const timer = setTimeout(
      () => {
        latest.current();
      },
      new Date(until).getTime() - now().getTime() + 1_000,
    );
    return () => {
      clearTimeout(timer);
    };
  }, [until, now]);
}
