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

/** Who is at the desk, how they leave it, and how they open what is closed there. */
export function AtDesk({ me, desk }: { me: Me; desk: NonNullable<Me['desk']> }) {
  const messages = useMessages();
  const texts = messages.deskComputersPage;
  const language = useLanguage();
  const confirm = useContext(Confirmation);
  useClosing(desk.full_until);
  return (
    <section aria-label={desk.computer} className={style['strip']}>
      <span>{texts.atIt(me.given_name, desk.computer)}</span>
      {desk.full_until != null && (
        <span>{texts.openUntil(hereText(desk.full_until, language))}</span>
      )}
      {!me.has_desk_pin && desk.full && <Link to="/account">{texts.setPin}</Link>}
      {!desk.full && (
        <Button quiet onPress={() => void confirm('strong')}>
          {messages.openAll}
        </Button>
      )}
      <ActButton path="/api/v1/auth/sign-out" input={{}}>
        {texts.lock}
      </ActButton>
    </section>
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
