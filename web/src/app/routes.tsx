import {
  createRootRoute,
  createRoute,
  createRouter,
  Link,
  type RouterHistory,
  useNavigate,
} from '@tanstack/react-router';
import { AccountPage } from '../features/account/account-page.tsx';
import { HomePage } from '../features/home/home-page.tsx';
import { SetUpPage } from '../features/set-up/set-up-page.tsx';
import { ReturnPage } from '../features/sign-in/return-page.tsx';
import { SignIn } from '../features/sign-in/sign-in.tsx';
import { useMessages } from '../i18n/context.ts';
import { Page } from '../ui/page.tsx';
import { Shell } from './shell.tsx';

const root = createRootRoute({ component: Shell, notFoundComponent: NotHere });

function NotHere() {
  const messages = useMessages();
  return (
    <Page title={messages.notHere}>
      <Link to="/">{messages.toStart}</Link>
    </Page>
  );
}

const home = createRoute({ getParentRoute: () => root, path: '/', component: HomePage });

const setUp = createRoute({
  getParentRoute: () => root,
  path: '/set-up',
  component: function SetUpRoute() {
    const navigate = useNavigate();
    return <SetUpPage onDone={() => void navigate({ to: '/account' })} />;
  },
});

const signIn = createRoute({
  getParentRoute: () => root,
  path: '/sign-in',
  component: function SignInRoute() {
    const messages = useMessages();
    const navigate = useNavigate();
    return (
      <Page title={messages.signInPage.title}>
        <SignIn onDone={() => void navigate({ to: '/' })} />
      </Page>
    );
  },
});

const text = (value: unknown): string =>
  typeof value === 'string' || typeof value === 'number' ? String(value) : '';

const signInReturn = createRoute({
  getParentRoute: () => root,
  path: '/sign-in/return',
  validateSearch: (search) => ({ state: text(search['state']), code: text(search['code']) }),
  component: function ReturnRoute() {
    const navigate = useNavigate();
    return (
      <ReturnPage
        {...signInReturn.useSearch()}
        onDone={() => void navigate({ to: '/', replace: true })}
        onStartOver={() => void navigate({ to: '/sign-in', replace: true })}
      />
    );
  },
});

const account = createRoute({
  getParentRoute: () => root,
  path: '/account',
  component: function AccountRoute() {
    const navigate = useNavigate();
    return <AccountPage onSignedOut={() => void navigate({ to: '/' })} />;
  },
});

const routeTree = root.addChildren([home, setUp, signIn, signInReturn, account]);

export const makeRouter = (history: RouterHistory) =>
  createRouter({
    routeTree,
    history,
    // Codes and secrets stand in addresses as they are, never as JSON.
    parseSearch: (search) => Object.fromEntries(new URLSearchParams(search)),
    stringifySearch: (search) => {
      const pairs = Object.entries(search).map(([name, value]) => [name, text(value)]);
      const query = new URLSearchParams(pairs).toString();
      return query === '' ? '' : `?${query}`;
    },
  });

declare module '@tanstack/react-router' {
  interface Register {
    router: ReturnType<typeof makeRouter>;
  }
}
