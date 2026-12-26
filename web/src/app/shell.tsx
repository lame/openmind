import { Link, Outlet, useNavigate } from '@tanstack/react-router';
import { useRead } from '../api/hooks.ts';
import { AskAgain } from '../features/sign-in/confirm.tsx';
import { settingsFor } from '../features/settings/parts.ts';
import { useMessages } from '../i18n/context.ts';
import { can, useMe } from '../parts/me.ts';
import { Branded } from './branded.tsx';
import style from './shell.module.css';

/** What is around every screen. */
export function Shell() {
  const messages = useMessages();
  const navigate = useNavigate();
  const { outcome } = useRead('/api/instance');
  const me = useMe();
  return (
    <Branded color={outcome?.type === 'ok' ? outcome.value.brand.color : undefined}>
      <AskAgain toAccount={() => void navigate({ to: '/account' })}>
        {outcome?.type === 'ok' && (
          <nav className={style['bar']} aria-label={messages.menu}>
            <Link to="/" className={style['home']}>
              {outcome.value.name}
            </Link>
            {can(me, 'schedule.view') && <Link to="/calendar">{messages.schedulePage.title}</Link>}
            {can(me, 'people.view') && <Link to="/clients">{messages.clientsPage.title}</Link>}
            {settingsFor(me).length > 0 && (
              <Link to="/settings">{messages.settingsPage.title}</Link>
            )}
            {me === null && <Link to="/sign-in">{messages.signIn}</Link>}
            {me != null && <Link to="/account">{messages.account}</Link>}
          </nav>
        )}
        <Outlet />
      </AskAgain>
    </Branded>
  );
}
