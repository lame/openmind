import {
  createRootRoute,
  createRoute,
  createRouter,
  Link,
  lazyRouteComponent,
  Outlet,
  type RouterHistory,
  useLocation,
  useNavigate,
  useRouter,
} from '@tanstack/react-router';
import { useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { useApi } from '../api/context.ts';
import { readEarly } from '../api/hooks.ts';
import { isDay } from '../domain/days.ts';
import { isMonth } from '../domain/months.ts';
import { readBoardPlace } from '../features/board/place.ts';
import { readCalendarPlace } from '../features/calendar/place.ts';
import type { CalendarPlace } from '../features/calendar/place.ts';
import { readReportsPlace } from '../features/reports/place.ts';
import { readPayPlace } from '../features/staff-pay/place.ts';
import { readHoursPlace } from '../features/time/place.ts';
import type { Wish } from '../features/booking/private-page.tsx';
import type { DeskPlace } from '../features/desk/today-page.tsx';
import type { AccountsShown } from '../features/accounts/accounts-page.tsx';
import { readClientPlace } from '../features/clients/part.ts';
import type { Filter } from '../features/clients/clients-page.tsx';
import type { Asked } from '../features/consent/consent-page.tsx';
import type { Asked as AskedForSite } from '../features/for-site/for-site-page.tsx';
import type { Asked as AskedOpenId } from '../features/openid/openid-page.tsx';
import type { SignOutAsked } from '../features/openid/sign-out-page.tsx';
import { HomePage } from '../features/home/home-page.tsx';
import type { BooksPlace } from '../features/books/books-page.tsx';
import type { SalesPlace } from '../features/sales/place.ts';
import type { SellPlace } from '../features/sales/sell-page.tsx';
import { inAddress, placeIn } from '../features/settings/variable-place.ts';
import { ReturnPage } from '../features/sign-in/return-page.tsx';
import { ShowSecond } from '../features/sign-in/again.tsx';
import { cameFrom, GO_ON, NameStep, SignIn } from '../features/sign-in/sign-in.tsx';
import { useMessages } from '../i18n/context.ts';
import type { AskedSite } from '../features/settings/website-settings.tsx';
import { readDoes } from '../parts/asked.ts';
import { isForStaff, loadsAnew, startOf } from '../parts/destinations.ts';
import type { Place } from '../parts/week-of-studio.tsx';
import { usePlatform } from '../platform/platform.ts';
import { NotLoaded } from '../ui/not-loaded.tsx';
import { Page } from '../ui/page.tsx';
import { Shell } from './shell.tsx';

const root = createRootRoute({
  validateSearch: readDoes,
  component: Shell,
  notFoundComponent: NotHere,
});

function NotHere() {
  const messages = useMessages();
  return (
    <Page title={messages.notHere}>
      <Link to="/">{messages.toStart}</Link>
    </Page>
  );
}

/** The last one counts if a name comes twice. */
const text = (value: unknown): string => (Array.isArray(value) ? one(value.at(-1)) : one(value));
const one = (value: unknown): string =>
  typeof value === 'string' || typeof value === 'number' ? String(value) : '';

/** What was said in the address, without what was left out. */
const saidIn = (search: Record<string, unknown>, names: readonly string[]) =>
  Object.fromEntries(
    names.map((name) => [name, text(search[name])] as const).filter(([, value]) => value !== ''),
  );

/** How someone comes in without leaving the page. What waits for them is read again by itself. */
const entry = {
  signIn: <SignIn onDone={() => undefined} />,
  name: <NameStep onDone={() => undefined} />,
};

/** For a page that has to know who signed in on it, and not in another tab. */
const signInHere = (onDone: () => void) => <SignIn onDone={onDone} />;

/** Which studio and week, for the calendar and the page for everyone. */
const readPlace = (search: Record<string, unknown>): Place => {
  const [studio, day] = [text(search['studio']), text(search['day'])];
  return { ...(studio !== '' && { studio }), ...(isDay(day) && { day }) };
};

const home = createRoute({
  getParentRoute: () => root,
  path: '/',
  validateSearch: readPlace,
  component: function HomeRoute() {
    const navigate = useNavigate();
    return (
      <HomePage
        place={home.useSearch()}
        entry={entry}
        onGo={(place) => void navigate({ to: '/', search: place })}
      />
    );
  },
});

const OwnHome = lazyRouteComponent(() => import('../features/start/start-page.tsx'), 'StartPage');
const ownHome = createRoute({
  getParentRoute: () => root,
  path: '/home',
  component: () => <OwnHome />,
});

const Visits = lazyRouteComponent(
  () => import('../features/booking/visits-page.tsx'),
  'VisitsPage',
);
/** The emails lead here. */
const bookings = createRoute({
  getParentRoute: () => root,
  path: '/bookings',
  component: () => <Visits entry={entry} />,
});
const Here = lazyRouteComponent(() => import('../features/here/here-page.tsx'), 'HerePage');
/** The tag and the code at the desk lead here. They are printed, so the address never changes. */
const here = createRoute({
  getParentRoute: () => root,
  path: '/here',
  validateSearch: readPlace,
  component: () => <Here studio={here.useSearch().studio} entry={entry} />,
});
const readWish = (search: Record<string, unknown>): Wish => {
  const option = text(search['option']);
  return { ...readPlace(search), ...(option !== '' && { option }) };
};
const Private = lazyRouteComponent(
  () => import('../features/booking/private-page.tsx'),
  'PrivatePage',
);
const book = createRoute({
  getParentRoute: () => root,
  path: '/book',
  validateSearch: readWish,
  component: function BookRoute() {
    const navigate = useNavigate();
    return (
      <Private
        wish={book.useSearch()}
        entry={entry}
        onGo={(wish) => void navigate({ to: '/book', search: wish })}
      />
    );
  },
});

const Videos = lazyRouteComponent(() => import('../features/videos/videos-page.tsx'), 'VideosPage');
const videos = createRoute({
  getParentRoute: () => root,
  path: '/videos',
  component: () => <Videos signIn={entry.signIn} />,
});
const Webinars = lazyRouteComponent(
  () => import('../features/webinars/webinars-page.tsx'),
  'WebinarsPage',
);
const webinars = createRoute({
  getParentRoute: () => root,
  path: '/webinars',
  component: () => <Webinars />,
});

// What only staff open is loaded only then.
const ManageVideos = lazyRouteComponent(
  () => import('../features/videos/manage-page.tsx'),
  'ManageVideosPage',
);
const manageVideos = createRoute({
  getParentRoute: () => root,
  path: '/videos/manage',
  component: () => <ManageVideos />,
});
const Online = lazyRouteComponent(() => import('../features/online/online-page.tsx'), 'OnlinePage');
const online = createRoute({
  getParentRoute: () => root,
  path: '/online',
  validateSearch: readPlace,
  component: function OnlineRoute() {
    const navigate = useNavigate();
    return (
      <Online
        studio={online.useSearch().studio}
        onStudio={(studio) => void navigate({ to: '/online', search: { studio } })}
      />
    );
  },
});

const Today = lazyRouteComponent(() => import('../features/desk/today-page.tsx'), 'TodayPage');
const today = createRoute({
  getParentRoute: () => root,
  path: '/today',
  validateSearch: (search: Record<string, unknown>): DeskPlace => {
    const session = text(search['session']);
    const person = text(search['person']);
    return {
      ...readPlace(search),
      ...(session !== '' && { session }),
      ...(person !== '' && { person }),
    };
  },
  component: function TodayRoute() {
    const navigate = useNavigate();
    return (
      <Today
        place={today.useSearch()}
        onGo={(place) => void navigate({ to: '/today', search: place })}
      />
    );
  },
});
const PrivateDesk = lazyRouteComponent(
  () => import('../features/desk/private-desk-page.tsx'),
  'PrivateDeskPage',
);
const privateDesk = createRoute({
  getParentRoute: () => root,
  path: '/private',
  validateSearch: readPlace,
  component: function PrivateDeskRoute() {
    const navigate = useNavigate();
    return (
      <PrivateDesk
        studio={privateDesk.useSearch().studio}
        onStudio={(studio) => void navigate({ to: '/private', search: { studio } })}
      />
    );
  },
});
const Courses = lazyRouteComponent(
  () => import('../features/courses/courses-page.tsx'),
  'CoursesPage',
);
const courses = createRoute({
  getParentRoute: () => root,
  path: '/courses',
  validateSearch: readPlace,
  component: function CoursesRoute() {
    const navigate = useNavigate();
    return (
      <Courses
        studio={courses.useSearch().studio}
        onStudio={(studio) => void navigate({ to: '/courses', search: { studio } })}
      />
    );
  },
});
const Calendar = lazyRouteComponent(
  () => import('../features/calendar/calendar-page.tsx'),
  'CalendarPage',
);
const calendar = createRoute({
  getParentRoute: () => root,
  path: '/calendar',
  validateSearch: (search: Record<string, unknown>): CalendarPlace => ({
    ...readPlace(search),
    ...readCalendarPlace(search),
  }),
  component: function CalendarRoute() {
    const navigate = useNavigate();
    return (
      <Calendar
        place={calendar.useSearch()}
        onGo={(place) => void navigate({ to: '/calendar', search: place })}
      />
    );
  },
});

const readFilter = (asked: Record<string, unknown>): Filter => {
  const [search, tag] = [text(asked['search']), text(asked['tag'])];
  const team = text(asked['team']) === 'only' ? 'only' : undefined;
  // One at a time, so that exactly one of the choices is open. The others are said too, because the
  // router keeps what is not named here.
  return search === ''
    ? { search: undefined, tag: tag === '' ? undefined : tag, team: tag === '' ? team : undefined }
    : { search, tag: undefined, team: undefined };
};
const Clients = lazyRouteComponent(
  () => import('../features/clients/clients-page.tsx'),
  'ClientsPage',
);
const clients = createRoute({
  getParentRoute: () => root,
  path: '/clients',
  validateSearch: readFilter,
  component: function ClientsRoute() {
    const navigate = useNavigate();
    const router = useRouter();
    const filter = clients.useSearch();
    return (
      <Clients
        filter={filter}
        onSearch={(search) => {
          // Whoever opened a client in the meantime is on the way there.
          if (router.latestLocation.pathname === clients.fullPath) {
            // A step back leaves the search, and does not go through it letter by letter.
            const replace = filter.search !== undefined;
            void navigate({ to: '/clients', search: { search }, replace });
          }
        }}
        onOpen={(person) => void navigate({ to: '/clients/$person', params: { person } })}
      />
    );
  },
});
const Client = lazyRouteComponent(
  () => import('../features/clients/client-page.tsx'),
  'ClientPage',
);
const client = createRoute({
  getParentRoute: () => root,
  path: '/clients/$person',
  validateSearch: readClientPlace,
  component: function ClientRoute() {
    const { person } = client.useParams();
    const navigate = useNavigate();
    return (
      <Client
        key={person}
        personId={person}
        part={client.useSearch().part}
        onJoined={(kept) => void navigate({ to: '/clients/$person', params: { person: kept } })}
        onErased={() => void navigate({ to: '/clients' })}
      />
    );
  },
});
const Doubles = lazyRouteComponent(
  () => import('../features/clients/doubles-page.tsx'),
  'DoublesPage',
);
const doubles = createRoute({
  getParentRoute: () => root,
  path: '/clients/doubles',
  component: function DoublesRoute() {
    const navigate = useNavigate();
    return (
      <Doubles
        onJoined={(kept) => void navigate({ to: '/clients/$person', params: { person: kept } })}
      />
    );
  },
});

const tags = createRoute({
  getParentRoute: () => root,
  path: '/clients/tags',
  component: lazyRouteComponent(
    () => import('../features/settings/client-settings.tsx'),
    'TagsPage',
  ),
});
const team = createRoute({
  getParentRoute: () => root,
  path: '/team',
  component: lazyRouteComponent(() => import('../features/settings/team-settings.tsx'), 'TeamPage'),
});

const Sell = lazyRouteComponent(() => import('../features/sales/sell-page.tsx'), 'SellPage');
const sell = createRoute({
  getParentRoute: () => root,
  path: '/sell',
  validateSearch: (search: Record<string, unknown>): SellPlace => {
    const [studio, person] = [text(search['studio']), text(search['person'])];
    return {
      ...(studio !== '' && { studio }),
      ...(person !== '' && { person }),
    };
  },
  component: function SellRoute() {
    const navigate = useNavigate();
    return (
      <Sell
        place={sell.useSearch()}
        onGo={(place) => void navigate({ to: '/sell', search: place })}
        onPaid={(order) => void navigate({ to: '/sales/$order', params: { order } })}
      />
    );
  },
});
const Sales = lazyRouteComponent(() => import('../features/sales/sales-page.tsx'), 'SalesPage');
const sales = createRoute({
  getParentRoute: () => root,
  path: '/sales',
  validateSearch: (search: Record<string, unknown>): SalesPlace => {
    const [month, wanted] = [text(search['month']), text(search['search'])];
    const [show, below] = [search['show'], Number(search['below'])];
    return {
      ...readPlace(search),
      ...((show === 'unpaid' || show === 'all') && { show }),
      ...(isMonth(month) && { month }),
      ...(wanted !== '' && { search: wanted }),
      ...(below > 0 && { below }),
    };
  },
  component: function SalesRoute() {
    const navigate = useNavigate();
    return (
      <Sales
        place={sales.useSearch()}
        onGo={(place) => void navigate({ to: '/sales', search: place })}
      />
    );
  },
});
const Sale = lazyRouteComponent(() => import('../features/sales/sale-page.tsx'), 'SalePage');
const sale = createRoute({
  getParentRoute: () => root,
  path: '/sales/$order',
  component: function SaleRoute() {
    const { order } = sale.useParams();
    return <Sale key={order} orderId={order} />;
  },
});

const Books = lazyRouteComponent(() => import('../features/books/books-page.tsx'), 'BooksPage');
const books = createRoute({
  getParentRoute: () => root,
  path: '/books',
  validateSearch: (search: Record<string, unknown>): BooksPlace => {
    const [merchant, month] = [text(search['merchant']), text(search['month'])];
    return {
      ...(merchant !== '' && { merchant }),
      ...(isMonth(month) && { month }),
    };
  },
  component: function BooksRoute() {
    const navigate = useNavigate();
    return (
      <Books
        place={books.useSearch()}
        onGo={(place) => void navigate({ to: '/books', search: place })}
      />
    );
  },
});
const Cash = lazyRouteComponent(() => import('../features/books/cash-page.tsx'), 'CashPage');
const cash = createRoute({
  getParentRoute: () => root,
  path: '/cash',
  validateSearch: readPlace,
  component: function CashRoute() {
    const navigate = useNavigate();
    return (
      <Cash
        studio={cash.useSearch().studio}
        onStudio={(studio) => void navigate({ to: '/cash', search: { studio } })}
      />
    );
  },
});

const Shop = lazyRouteComponent(() => import('../features/shop/shop-page.tsx'), 'ShopPage');
const prices = createRoute({
  getParentRoute: () => root,
  path: '/prices',
  validateSearch: (search: Record<string, unknown>): { studio?: string; only?: string } => {
    const [studio, only] = [text(search['studio']), text(search['only'])];
    return { ...(studio !== '' && { studio }), ...(only !== '' && { only }) };
  },
  component: function PricesRoute() {
    const navigate = useNavigate();
    const { studio: chosen, only } = prices.useSearch();
    return (
      <Shop
        studio={chosen}
        only={only}
        onStudio={(studio) => void navigate({ to: '/prices', search: { studio } })}
      />
    );
  },
});

// Links to these load the page anew: only then may it show the form of Stripe.
const SaveCard = lazyRouteComponent(
  () => import('../features/pay/save-card-page.tsx'),
  'SaveCardPage',
);
const saveCard = createRoute({
  getParentRoute: () => root,
  path: '/pay/card/$studio',
  component: function SaveCardRoute() {
    const { studio } = saveCard.useParams();
    const { searchStr } = useLocation();
    return <SaveCard studioId={studio} search={searchStr} />;
  },
});
const Pay = lazyRouteComponent(() => import('../features/pay/pay-page.tsx'), 'PayPage');
const pay = createRoute({
  getParentRoute: () => root,
  path: '/pay/$order',
  component: function PayRoute() {
    const { order } = pay.useParams();
    return <Pay key={order} orderId={order} />;
  },
});

const proposals = createRoute({
  getParentRoute: () => root,
  path: '/proposals',
  component: lazyRouteComponent(
    () => import('../features/proposals/proposals-page.tsx'),
    'ProposalsPage',
  ),
});
const Proposal = lazyRouteComponent(
  () => import('../features/proposals/proposal-page.tsx'),
  'ProposalPage',
);
const proposal = createRoute({
  getParentRoute: () => root,
  path: '/proposals/$set',
  component: function ProposalRoute() {
    const { set } = proposal.useParams();
    return <Proposal key={set} id={set} />;
  },
});

const Consent = lazyRouteComponent(
  () => import('../features/consent/consent-page.tsx'),
  'ConsentPage',
);
/** What a program may leave out, by its names in OAuth. */
const ASKED = [
  'response_type',
  'scope',
  'state',
  'code_challenge',
  'code_challenge_method',
  'resource',
] as const;
/** Where a program sends a person to ask them. */
const consent = createRoute({
  getParentRoute: () => root,
  path: '/oauth/authorize',
  validateSearch: (search): Asked => ({
    ...saidIn(search, ASKED),
    client_id: text(search['client_id']),
    redirect_uri: text(search['redirect_uri']),
  }),
  component: function ConsentRoute() {
    return <Consent asked={consent.useSearch()} {...entry} />;
  },
});

const Code = lazyRouteComponent(() => import('../features/consent/consent-page.tsx'), 'CodePage');
/** Shows the code to someone whose program runs where no browser is. */
const programCode = createRoute({
  getParentRoute: () => root,
  path: '/oauth/code',
  // Only what looks like a code of ours, so that nobody can put words of their own on this page.
  validateSearch: (search) => ({ code: /^[\w-]{43}$/.exec(text(search['code']))?.[0] ?? '' }),
  component: function CodeRoute() {
    return <Code {...programCode.useSearch()} />;
  },
});

const ForSite = lazyRouteComponent(
  () => import('../features/for-site/for-site-page.tsx'),
  'ForSitePage',
);
/** Where a website of the studio sends a person who signs in with more than an emailed code. */
const forSite = createRoute({
  getParentRoute: () => root,
  path: '/sign-in/for-site',
  validateSearch: (search): AskedForSite => ({
    site_id: text(search['site_id']),
    return_to: text(search['return_to']),
    state: text(search['state']),
    code_challenge: text(search['code_challenge']),
    code_challenge_method: text(search['code_challenge_method']),
  }),
  component: function ForSiteRoute() {
    return <ForSite asked={forSite.useSearch()} {...entry} />;
  },
});

const OPEN_ID = [
  'response_type',
  'response_mode',
  'scope',
  'state',
  'nonce',
  'code_challenge',
  'code_challenge_method',
  'prompt',
  'max_age',
] as const;
const OpenId = lazyRouteComponent(() => import('../features/openid/openid-page.tsx'), 'OpenIdPage');
/** Where a website with its own server sends a person who signs in, by the standard. */
const openId = createRoute({
  getParentRoute: () => root,
  path: '/oidc/authorize',
  validateSearch: (search): AskedOpenId => ({
    ...saidIn(search, OPEN_ID),
    client_id: text(search['client_id']),
    redirect_uri: text(search['redirect_uri']),
  }),
  component: function OpenIdRoute() {
    return <OpenId asked={openId.useSearch()} signIn={signInHere} name={entry.name} />;
  },
});

const LEAVES = ['client_id', 'id_token_hint', 'post_logout_redirect_uri', 'state'] as const;
const OpenIdSignOut = lazyRouteComponent(
  () => import('../features/openid/sign-out-page.tsx'),
  'OpenIdSignOutPage',
);
/** And where it sends them after they signed out there. */
const openIdSignOut = createRoute({
  getParentRoute: () => root,
  path: '/oidc/sign-out',
  validateSearch: (search): SignOutAsked => saidIn(search, LEAVES),
  component: function OpenIdSignOutRoute() {
    return <OpenIdSignOut asked={openIdSignOut.useSearch()} />;
  },
});

const Accounts = lazyRouteComponent(
  () => import('../features/accounts/accounts-page.tsx'),
  'AccountsPage',
);
const accounts = createRoute({
  getParentRoute: () => root,
  path: '/accounts',
  validateSearch: (search): { show?: AccountsShown } =>
    search['show'] === 'blocked' ? { show: 'blocked' } : {},
  component: function AccountsRoute() {
    const navigate = useNavigate();
    return (
      <Accounts
        show={accounts.useSearch().show ?? 'recent'}
        onShow={(show) => void navigate({ to: '/accounts', search: { show } })}
      />
    );
  },
});

const Hub = lazyRouteComponent(() => import('../parts/hub.tsx'), 'HubPage');
const HubParts = lazyRouteComponent(() => import('../parts/hub.tsx'), 'HubParts');
/** What someone looks for in the list of all parts. */
const readFind = ({ find }: Record<string, unknown>): { find?: string | undefined } =>
  typeof find === 'string' ? { find } : {};
const settings = createRoute({
  getParentRoute: () => root,
  path: '/settings',
  component: () => (
    <Hub hub="settings">
      <Outlet />
    </Hub>
  ),
});
const Websites = lazyRouteComponent(
  () => import('../features/settings/website-settings.tsx'),
  'WebsiteSettings',
);

const texts = (value: unknown): string[] => (Array.isArray(value) ? value : [value]).map(text);

/** What a link asks to add. Without an address, it asks for nothing. */
const readAskedSite = (search: Record<string, unknown>): { asked?: AskedSite } => {
  const [origins, returns] = [texts(search['origin']), texts(search['return'])];
  const asked = {
    name: text(search['name']),
    origins: origins.filter((one) => one !== ''),
    returns: returns.filter((one) => one !== ''),
    sign_in: text(search['sign_in']) === '1',
    payment: text(search['payment']) === '1',
  };
  return asked.origins.length === 0 ? {} : { asked };
};
const websites = createRoute({
  getParentRoute: () => settings,
  path: '/websites',
  validateSearch: (search: Record<string, unknown>) => search,
  component: function WebsitesRoute() {
    const navigate = useNavigate();
    return (
      <Websites
        asked={readAskedSite(websites.useSearch()).asked}
        onAnswered={() => void navigate({ to: '/settings/websites', search: {}, replace: true })}
      />
    );
  },
});
const Variables = lazyRouteComponent(
  () => import('../features/settings/variable-settings.tsx'),
  'VariableSettings',
);
const variables = createRoute({
  getParentRoute: () => settings,
  path: '/variables',
  validateSearch: (search: Record<string, unknown>): { for?: string } =>
    inAddress(placeIn(text(search['for']))),
  component: function VariablesRoute() {
    return <Variables place={placeIn(variables.useSearch().for)} />;
  },
});

const Start = lazyRouteComponent(
  () => import('../features/settings/start-settings.tsx'),
  'StartSettings',
);
const start = createRoute({
  getParentRoute: () => settings,
  path: '/start',
  validateSearch: (search: Record<string, unknown>) => {
    const part = text(search['part']);
    return part === '' ? {} : { part };
  },
  component: function StartRoute() {
    const navigate = useNavigate();
    const { part } = start.useSearch();
    return (
      <Start
        part={part}
        onPart={(next) => void navigate({ to: '/settings/start', search: { part: next } })}
      />
    );
  },
});

const settingsParts = [
  start,
  websites,
  variables,
  createRoute({
    getParentRoute: () => settings,
    path: '/',
    validateSearch: readFind,
    component: () => <HubParts hub="settings" />,
  }),
  createRoute({
    getParentRoute: () => settings,
    path: '/company',
    component: lazyRouteComponent(
      () => import('../features/settings/company-settings.tsx'),
      'CompanySettings',
    ),
  }),
  createRoute({
    getParentRoute: () => settings,
    path: '/sign-in',
    component: lazyRouteComponent(
      () => import('../features/settings/sign-in-settings.tsx'),
      'SignInSettings',
    ),
  }),
  createRoute({
    getParentRoute: () => settings,
    path: '/desks',
    component: lazyRouteComponent(
      () => import('../features/settings/desk-computers.tsx'),
      'DeskComputers',
    ),
  }),
  createRoute({
    getParentRoute: () => settings,
    path: '/studios',
    component: lazyRouteComponent(
      () => import('../features/settings/studio-settings.tsx'),
      'StudioSettings',
    ),
  }),
  createRoute({
    getParentRoute: () => settings,
    path: '/offer',
    component: lazyRouteComponent(
      () => import('../features/settings/offer-settings.tsx'),
      'OfferSettings',
    ),
  }),
  createRoute({
    getParentRoute: () => settings,
    path: '/products',
    component: lazyRouteComponent(
      () => import('../features/settings/product-settings.tsx'),
      'ProductSettings',
    ),
  }),
  createRoute({
    getParentRoute: () => settings,
    path: '/payments',
    component: lazyRouteComponent(
      () => import('../features/settings/payment-settings.tsx'),
      'PaymentSettings',
    ),
  }),
  createRoute({
    getParentRoute: () => settings,
    path: '/connections',
    component: lazyRouteComponent(
      () => import('../features/settings/connection-settings.tsx'),
      'ConnectionSettings',
    ),
  }),
  createRoute({
    getParentRoute: () => settings,
    path: '/texts',
    component: lazyRouteComponent(
      () => import('../features/settings/text-settings.tsx'),
      'TextSettings',
    ),
  }),
  createRoute({
    getParentRoute: () => settings,
    path: '/private',
    component: lazyRouteComponent(
      () => import('../features/settings/private-settings.tsx'),
      'PrivateSettings',
    ),
  }),
  createRoute({
    getParentRoute: () => settings,
    path: '/rules',
    component: lazyRouteComponent(
      () => import('../features/settings/rules-settings.tsx'),
      'RulesSettings',
    ),
  }),
  createRoute({
    getParentRoute: () => settings,
    path: '/check-in',
    component: lazyRouteComponent(
      () => import('../features/settings/own-check-in.tsx'),
      'OwnCheckIn',
    ),
  }),
  createRoute({
    getParentRoute: () => settings,
    path: '/forms',
    component: lazyRouteComponent(
      () => import('../features/settings/forms-settings.tsx'),
      'FormsSettings',
    ),
  }),
  createRoute({
    getParentRoute: () => settings,
    path: '/programs',
    component: lazyRouteComponent(
      () => import('../features/settings/program-settings.tsx'),
      'ProgramSettings',
    ),
  }),
  createRoute({
    getParentRoute: () => settings,
    path: '/backups',
    component: lazyRouteComponent(
      () => import('../features/settings/backup-settings.tsx'),
      'BackupSettings',
    ),
  }),
  createRoute({
    getParentRoute: () => settings,
    path: '/health',
    component: lazyRouteComponent(
      () => import('../features/settings/health-settings.tsx'),
      'HealthSettings',
    ),
  }),
  createRoute({
    getParentRoute: () => settings,
    path: '/moving',
    component: lazyRouteComponent(
      () => import('../features/settings/moving-settings.tsx'),
      'MovingSettings',
    ),
  }),
  createRoute({
    getParentRoute: () => settings,
    path: '/import',
    component: lazyRouteComponent(
      () => import('../features/import/import-settings.tsx'),
      'ImportSettings',
    ),
  }),
  createRoute({
    getParentRoute: () => settings,
    path: '/export',
    component: lazyRouteComponent(
      () => import('../features/export/export-settings.tsx'),
      'ExportSettings',
    ),
  }),
] as const;

const Board = lazyRouteComponent(() => import('../features/board/board-page.tsx'), 'BoardPage');
const board = createRoute({
  getParentRoute: () => root,
  path: '/board',
  validateSearch: readBoardPlace,
  component: function BoardRoute() {
    const navigate = useNavigate();
    return (
      <Board
        place={readBoardPlace({ ...board.useSearch() })}
        onGo={(place) => void navigate({ to: '/board', search: place })}
      />
    );
  },
});

const Substitutes = lazyRouteComponent(
  () => import('../features/substitutes/substitutes-page.tsx'),
  'SubstitutesPage',
);
const substitutes = createRoute({
  getParentRoute: () => root,
  path: '/substitutes',
  validateSearch: (search: Record<string, unknown>): Pick<Place, 'studio'> => {
    const studio = text(search['studio']);
    return studio === '' ? {} : { studio };
  },
  component: function SubstitutesRoute() {
    const navigate = useNavigate();
    return (
      <Substitutes
        studio={substitutes.useSearch().studio}
        onPick={(studio) => void navigate({ to: '/substitutes', search: { studio } })}
      />
    );
  },
});

const Hours = lazyRouteComponent(() => import('../features/time/hours-page.tsx'), 'HoursPage');
const hours = createRoute({
  getParentRoute: () => root,
  path: '/hours',
  validateSearch: readHoursPlace,
  component: function HoursRoute() {
    const navigate = useNavigate();
    return (
      <Hours
        place={readHoursPlace({ ...hours.useSearch() })}
        onGo={(place) => void navigate({ to: '/hours', search: place })}
      />
    );
  },
});

const Reports = lazyRouteComponent(
  () => import('../features/reports/reports-page.tsx'),
  'ReportsPage',
);
const reports = createRoute({
  getParentRoute: () => root,
  path: '/reports',
  validateSearch: readReportsPlace,
  component: function ReportsRoute() {
    const navigate = useNavigate();
    return (
      <Reports
        place={reports.useSearch()}
        onGo={(place) => void navigate({ to: '/reports', search: place })}
      />
    );
  },
});

const StaffPay = lazyRouteComponent(
  () => import('../features/staff-pay/staff-pay-page.tsx'),
  'StaffPayPage',
);
const staffPay = createRoute({
  getParentRoute: () => root,
  path: '/staff-pay',
  validateSearch: readPayPlace,
  component: function StaffPayRoute() {
    const navigate = useNavigate();
    return (
      <StaffPay
        place={staffPay.useSearch()}
        onGo={(place) => void navigate({ to: '/staff-pay', search: place })}
      />
    );
  },
});

const marketing = createRoute({
  getParentRoute: () => root,
  path: '/marketing',
  component: () => (
    <Hub hub="marketing">
      <Outlet />
    </Hub>
  ),
});
const Posts = lazyRouteComponent(() => import('../features/marketing/posts-tab.tsx'), 'PostsTab');
const posts = createRoute({
  getParentRoute: () => marketing,
  path: '/posts',
  validateSearch: (search: Record<string, unknown>): { day?: string } => {
    const day = text(search['day']);
    return isDay(day) ? { day } : {};
  },
  component: function PostsRoute() {
    const navigate = useNavigate();
    return (
      <Posts
        day={posts.useSearch().day}
        onGo={(day) =>
          void navigate({
            to: '/marketing/posts',
            search: day === undefined ? {} : { day },
          })
        }
      />
    );
  },
});
const Plan = lazyRouteComponent(() => import('../features/marketing/plan-page.tsx'), 'PlanPage');
const plan = createRoute({
  getParentRoute: () => marketing,
  path: '/plans/$plan',
  component: function PlanRoute() {
    const { plan: id } = plan.useParams();
    return <Plan key={id} planId={id} />;
  },
});
const Flag = lazyRouteComponent(() => import('../features/flags/flag-page.tsx'), 'FlagPage');
const flag = createRoute({
  getParentRoute: () => marketing,
  path: '/flags/$flag',
  component: function FlagRoute() {
    const { flag: key } = flag.useParams();
    return <Flag key={key} flagKey={key} />;
  },
});
const marketingParts = [
  createRoute({
    getParentRoute: () => marketing,
    path: '/',
    validateSearch: readFind,
    component: () => <HubParts hub="marketing" />,
  }),
  posts,
  plan,
  flag,
  createRoute({
    getParentRoute: () => marketing,
    path: '/flags',
    component: lazyRouteComponent(() => import('../features/flags/flags-tab.tsx'), 'FlagsTab'),
  }),
  createRoute({
    getParentRoute: () => marketing,
    path: '/segments',
    component: lazyRouteComponent(
      () => import('../features/flags/segments-tab.tsx'),
      'SegmentsTab',
    ),
  }),
  createRoute({
    getParentRoute: () => marketing,
    path: '/metrics',
    component: lazyRouteComponent(() => import('../features/flags/metrics-tab.tsx'), 'MetricsTab'),
  }),
  createRoute({
    getParentRoute: () => marketing,
    path: '/plans',
    component: lazyRouteComponent(() => import('../features/marketing/plans-tab.tsx'), 'PlansTab'),
  }),
  createRoute({
    getParentRoute: () => marketing,
    path: '/ideas',
    component: lazyRouteComponent(() => import('../features/marketing/ideas-tab.tsx'), 'IdeasTab'),
  }),
  createRoute({
    getParentRoute: () => marketing,
    path: '/emails',
    component: lazyRouteComponent(
      () => import('../features/marketing/emails-tab.tsx'),
      'EmailsTab',
    ),
  }),
  createRoute({
    getParentRoute: () => marketing,
    path: '/channels',
    component: lazyRouteComponent(
      () => import('../features/marketing/channels-tab.tsx'),
      'ChannelsTab',
    ),
  }),
  createRoute({
    getParentRoute: () => marketing,
    path: '/media',
    component: lazyRouteComponent(() => import('../features/marketing/media-tab.tsx'), 'MediaTab'),
  }),
  createRoute({
    getParentRoute: () => marketing,
    path: '/codes',
    component: lazyRouteComponent(() => import('../features/marketing/codes-tab.tsx'), 'CodesTab'),
  }),
  createRoute({
    getParentRoute: () => marketing,
    path: '/friends',
    component: lazyRouteComponent(
      () => import('../features/marketing/friends-tab.tsx'),
      'FriendsTab',
    ),
  }),
  createRoute({
    getParentRoute: () => marketing,
    path: '/feeds',
    component: lazyRouteComponent(() => import('../features/marketing/feeds-tab.tsx'), 'FeedsTab'),
  }),
  createRoute({
    getParentRoute: () => marketing,
    path: '/tests',
    component: lazyRouteComponent(() => import('../features/marketing/tests-tab.tsx'), 'TestsTab'),
  }),
] as const;

const Stop = lazyRouteComponent(() => import('../features/stop/stop-page.tsx'), 'StopPage');
/** The link at the end of an email with news leads here. */
const stop = createRoute({
  getParentRoute: () => root,
  path: '/stop/$token',
  component: function StopRoute() {
    return <Stop token={stop.useParams().token} />;
  },
});

const Pause = lazyRouteComponent(() => import('../features/stop/stop-page.tsx'), 'PausePage');
/** And the one that ends only the emails that ask someone to come back. */
const pause = createRoute({
  getParentRoute: () => root,
  path: '/pause/$token',
  component: function PauseRoute() {
    return <Pause token={pause.useParams().token} />;
  },
});

const Letter = lazyRouteComponent(() => import('../features/letter/letter-page.tsx'), 'LetterPage');
/** And the one in an email that sent itself: to answer, to take what it offers, or for the language. */
const letter = createRoute({
  getParentRoute: () => root,
  path: '/hello/$token',
  component: function LetterRoute() {
    return <Letter token={letter.useParams().token} />;
  },
});

const SetUp = lazyRouteComponent(() => import('../features/set-up/set-up-page.tsx'), 'SetUpPage');
const setUp = createRoute({
  getParentRoute: () => root,
  path: '/set-up',
  component: function SetUpRoute() {
    const navigate = useNavigate();
    return (
      <SetUp onDone={() => void navigate({ to: '/staff-side', search: { to: '/account' } })} />
    );
  },
});

/** Goes where the person wanted to go before they signed in. */
function useGoOn(): (wanted: string) => Promise<void> {
  const { history } = useRouter();
  const { leave } = usePlatform();
  const api = useApi();
  const queries = useQueryClient();
  return async (wanted) => {
    // Whoever wanted no page in particular goes to their own start.
    const me = wanted === '/' ? await readEarly({ api, queries }, '/api/v1/me') : undefined;
    const address = me === undefined ? wanted : startOf(me.type === 'ok' ? me.value : null);
    if (loadsAnew(address)) {
      leave(address);
    } else {
      history.replace(address);
    }
  };
}

/** The staff side never leads to itself, which would go round and round. */
const staffSideTarget = (searchStr: string, origin: string): string => {
  const address = cameFrom(searchStr, origin);
  return address === '/staff-side' || address.startsWith('/staff-side?') ? '/' : address;
};

const showSecond = (onDone: () => void) => <ShowSecond onDone={onDone} />;

const signIn = createRoute({
  getParentRoute: () => root,
  path: '/sign-in',
  validateSearch: (search: Record<string, unknown>): { to?: string } => {
    const to = text(search['to']);
    return to === '' ? {} : { to };
  },
  component: function SignInRoute() {
    const messages = useMessages();
    const { searchStr } = useLocation();
    const { origin } = usePlatform();
    const goOn = useGoOn();
    return (
      <Page title={messages.signInPage.title}>
        <SignIn
          onDone={() => {
            void goOn(cameFrom(searchStr, origin));
          }}
        />
      </Page>
    );
  },
});

const signInReturn = createRoute({
  getParentRoute: () => root,
  path: '/sign-in/return',
  component: function ReturnRoute() {
    const navigate = useNavigate();
    // They come after the #, so no server and no log ever sees them.
    const { hash } = useLocation();
    const [back] = useState(() => new URLSearchParams(hash));
    const { history } = useRouter();
    const { kept } = usePlatform();
    const goOn = useGoOn();
    return (
      <ReturnPage
        state={back.get('state') ?? ''}
        code={back.get('code') ?? ''}
        onRead={() => {
          history.replace('/sign-in/return');
        }}
        onDone={() => {
          void goOn(kept.take(GO_ON) ?? '/');
        }}
        onStartOver={() => void navigate({ to: '/sign-in', replace: true })}
      />
    );
  },
});

const Connected = lazyRouteComponent(
  () => import('../features/settings/connection-return.tsx'),
  'ConnectionReturn',
);
const connectionReturn = createRoute({
  getParentRoute: () => root,
  path: '/connections/return',
  component: function ConnectionReturnRoute() {
    const navigate = useNavigate();
    // After the # where the provider can do that, or else in the question.
    const { hash, searchStr } = useLocation();
    const [back] = useState(() => new URLSearchParams(hash === '' ? searchStr : hash));
    const { history } = useRouter();
    return (
      <Connected
        state={back.get('state') ?? ''}
        code={back.get('code') ?? ''}
        onRead={() => {
          history.replace('/connections/return');
        }}
        onDone={(from) =>
          void navigate(
            from === 'week'
              ? { to: '/board', search: { view: 'week' }, replace: true }
              : { to: '/settings/connections', replace: true },
          )
        }
      />
    );
  },
});

const Account = lazyRouteComponent(
  () => import('../features/account/account-page.tsx'),
  'AccountPage',
);
const account = createRoute({
  getParentRoute: () => root,
  path: '/account',
  component: function AccountRoute() {
    const navigate = useNavigate();
    return <Account onSignedOut={() => void navigate({ to: '/' })} />;
  },
});

const StaffSide = lazyRouteComponent(
  () => import('../features/account/staff-side.tsx'),
  'StaffSidePage',
);
const staffSide = createRoute({
  getParentRoute: () => root,
  path: '/staff-side',
  validateSearch: (search: Record<string, unknown>): { to?: string } => {
    const to = text(search['to']);
    return to === '' ? {} : { to };
  },
  component: function StaffSideRoute() {
    const { searchStr } = useLocation();
    const { origin } = usePlatform();
    const { history } = useRouter();
    const goOn = useGoOn();
    const target = staffSideTarget(searchStr, origin);
    const goTo = () => {
      void goOn(target);
    };
    const later = () => {
      // Loaded anew, a page of the staff would not know that they were led here, and do it again.
      if (isForStaff(target.split(/[?#]/)[0] ?? '')) {
        history.replace(target);
      } else {
        goTo();
      }
    };
    return <StaffSide again={showSecond} signIn={entry.signIn} onDone={goTo} onLater={later} />;
  },
});

const routeTree = root.addChildren([
  home,
  ownHome,
  bookings,
  here,
  book,
  today,
  privateDesk,
  courses,
  online,
  videos,
  manageVideos,
  webinars,
  calendar,
  substitutes,
  clients,
  client,
  doubles,
  tags,
  team,
  sell,
  sales,
  books,
  cash,
  sale,
  prices,
  saveCard,
  pay,
  proposals,
  proposal,
  consent,
  programCode,
  forSite,
  openId,
  openIdSignOut,
  accounts,
  settings.addChildren(settingsParts),
  connectionReturn,
  board,
  hours,
  reports,
  staffPay,
  marketing.addChildren(marketingParts),
  stop,
  pause,
  letter,
  setUp,
  signIn,
  signInReturn,
  account,
  staffSide,
]);

export const makeRouter = (history: RouterHistory) =>
  createRouter({
    routeTree,
    history,
    // Such as after a release, when a file of the last one is gone. A new start finds the new ones.
    defaultErrorComponent: () => (
      <NotLoaded
        onAgain={() => {
          window.location.reload();
        }}
      />
    ),
    // Codes and secrets stand in addresses as they are, never as JSON.
    parseSearch: (search) => {
      const pairs = new URLSearchParams(search);
      // A name that comes twice, such as two addresses of a website, keeps all that it has.
      const all = (name: string, last: string) => {
        const values = pairs.getAll(name);
        return values.length > 1 ? values : last;
      };
      return Object.fromEntries([...pairs].map(([name, last]) => [name, all(name, last)]));
    },
    stringifySearch: (search) => {
      const pairs = Object.entries(search).flatMap(([name, value]) =>
        // What is not chosen has no place in an address, not even an empty one.
        value === undefined ? [] : texts(value).map((one) => [name, one]),
      );
      const query = new URLSearchParams(pairs).toString();
      return query === '' ? '' : `?${query}`;
    },
  });

declare module '@tanstack/react-router' {
  interface Register {
    router: ReturnType<typeof makeRouter>;
  }
}
