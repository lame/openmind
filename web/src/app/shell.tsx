import { Link, Outlet, useNavigate } from '@tanstack/react-router';
import { useRead } from '../api/hooks.ts';
import { AskAgain } from '../features/sign-in/confirm.tsx';
import { useMessages } from '../i18n/context.ts';
import { useMe } from '../parts/me.ts';
import style from './shell.module.css';

/** What is around every screen. */
export function Shell() {
  const messages = useMessages();
  const navigate = useNavigate();
  const { outcome } = useRead('/api/instance');
  const me = useMe();
  return (
    <AskAgain toAccount={() => void navigate({ to: '/account' })}>
      {outcome?.type === 'ok' && (
        <nav className={style['bar']} aria-label={messages.menu}>
          <Link to="/" className={style['home']}>
            {outcome.value.name}
          </Link>
          {me === null && <Link to="/sign-in">{messages.signIn}</Link>}
          {me != null && <Link to="/account">{messages.account}</Link>}
        </nav>
      )}
      <Outlet />
    </AskAgain>
  );
}
