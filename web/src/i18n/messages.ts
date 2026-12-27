import { account } from './texts/account.ts';
import { backups } from './texts/backups.ts';
import { board } from './texts/board.ts';
import { time } from './texts/time.ts';
import { booking } from './texts/booking.ts';
import { clients } from './texts/clients.ts';
import { history } from './texts/history.ts';
import { joining } from './texts/joining.ts';
import { notes } from './texts/notes.ts';
import { courses } from './texts/courses.ts';
import { desk } from './texts/desk.ts';
import { forms } from './texts/forms.ts';
import { general } from './texts/general.ts';
import { emailsPage } from './texts/emails.ts';
import { flagsPage } from './texts/flags.ts';
import { feedsPage } from './texts/feeds.ts';
import { exports } from './texts/export.ts';
import { imports } from './texts/import.ts';
import { marketing } from './texts/marketing.ts';
import { options } from './texts/options.ts';
import { problems, wrongFields } from './texts/problems.ts';
import { programs } from './texts/programs.ts';
import { websites } from './texts/websites.ts';
import { proposals } from './texts/proposals.ts';
import { rules } from './texts/rules.ts';
import { schedule } from './texts/schedule.ts';
import { setUp } from './texts/set-up.ts';
import { settings } from './texts/settings.ts';
import { connections } from './texts/connections.ts';
import { products } from './texts/products.ts';
import { held } from './texts/held.ts';
import { books } from './texts/books.ts';
import { credit } from './texts/credit.ts';
import { codesPage } from './texts/codes.ts';
import { referralsPage } from './texts/referrals.ts';
import { discounts } from './texts/discounts.ts';
import { sales } from './texts/sales.ts';
import { owned, pay, shop } from './texts/shop.ts';
import { signIn } from './texts/sign-in.ts';
import { substitutes } from './texts/substitutes.ts';
import { testsPage } from './texts/tests.ts';
import { variables } from './texts/variables.ts';

export type AppLanguage = 'en' | 'es';

const inOne = (language: AppLanguage) => ({
  ...general[language],
  problems: problems[language],
  wrongFields: wrongFields[language],
  signInPage: signIn[language],
  setUpPage: setUp[language],
  accountPage: account[language],
  importPage: imports[language],
  exportPage: exports[language],
  backupsPage: backups[language],
  programsPage: programs[language],
  websitesPage: websites[language],
  proposalsPage: proposals[language],
  boardPage: board[language],
  timePage: time[language],
  bookingPage: booking[language],
  deskPage: desk[language],
  coursesPage: courses[language],
  optionsPage: options[language],
  rulesPage: rules[language],
  formsPage: forms[language],
  substitutesPage: substitutes[language],
  schedulePage: schedule[language],
  marketingPage: marketing[language],
  emailsPage: emailsPage[language],
  feedsPage: feedsPage[language],
  codesPage: codesPage[language],
  referralsPage: referralsPage[language],
  flagsPage: flagsPage[language],
  testsPage: testsPage[language],
  variablesPage: variables[language],
  settingsPage: settings[language],
  clientsPage: clients[language],
  notesPage: notes[language],
  historyPage: history[language],
  joiningPage: joining[language],
  shopPage: shop[language],
  salesPage: sales[language],
  booksPage: books[language],
  connectionsPage: connections[language],
  creditPage: credit[language],
  discountsPage: discounts[language],
  heldPage: held[language],
  productsPage: products[language],
  payPage: pay[language],
  ownedPage: owned[language],
});

export type Messages = ReturnType<typeof inOne>;
const MESSAGES: Readonly<Record<AppLanguage, Messages>> = {
  en: inOne('en'),
  es: inOne('es'),
};

export const messagesIn = (language: AppLanguage): Messages => MESSAGES[language];

/** The first language of the reader that the app speaks. */
export function pickLanguage(wanted: readonly string[]): AppLanguage {
  const spoken = wanted.map((tag) => tag.toLowerCase().split('-')[0]);
  return spoken.find((tag) => tag === 'en' || tag === 'es') ?? 'en';
}
