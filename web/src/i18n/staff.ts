import { autoEmailsPage } from './texts/auto-emails.ts';
import { calendar } from './texts/calendar.ts';
import { health } from './texts/health.ts';
import { backups } from './texts/backups.ts';
import { board } from './texts/board.ts';
import { books } from './texts/books.ts';
import { month } from './texts/month.ts';
import { accounts } from './texts/accounts.ts';
import { clients } from './texts/clients.ts';
import { connections } from './texts/connections.ts';
import { deskComputers } from './texts/desk-computers.ts';
import { desk } from './texts/desk.ts';
import { feedsPage } from './texts/feeds.ts';
import { flagsPage } from './texts/flags.ts';
import { forms } from './texts/forms.ts';
import { history } from './texts/history.ts';
import { imports } from './texts/import.ts';
import { joining } from './texts/joining.ts';
import { marketing } from './texts/marketing.ts';
import { moving } from './texts/moving.ts';
import { menu } from './texts/menu.ts';
import { notes } from './texts/notes.ts';
import { options } from './texts/options.ts';
import { products } from './texts/products.ts';
import { proposals } from './texts/proposals.ts';
import { ownCheckIn } from './texts/own-check-in.ts';
import { rules } from './texts/rules.ts';
import { sales } from './texts/sales.ts';
import { scan } from './texts/scan.ts';
import { setUp } from './texts/set-up.ts';
import { settings } from './texts/settings.ts';
import { start } from './texts/start.ts';
import { substitutes } from './texts/substitutes.ts';
import { testsPage } from './texts/tests.ts';
import { time } from './texts/time.ts';
import { variables } from './texts/variables.ts';
import { exports } from './texts/export.ts';
import { favorites } from './texts/favorites.ts';
import { groupsPage } from './texts/groups.ts';
import { parts } from './texts/parts.ts';
import { practice } from './texts/practice.ts';
import { readers } from './texts/readers.ts';
import { reports } from './texts/reports.ts';
import { staffPay } from './texts/staff-pay.ts';
import { outagesAtWork } from './texts/outages.ts';
import { online } from './texts/online.ts';
import { videosOffice } from './texts/videos-office.ts';
import type { AppLanguage } from './language.ts';

/** What only the staff read. It is loaded once one of their screens, or their menu, asks for it. */
export const staff = (language: AppLanguage) => ({
  setUpPage: setUp[language],
  importPage: imports[language],
  backupsPage: backups[language],
  healthPage: health[language],
  movingPage: moving[language],
  proposalsPage: proposals[language],
  boardPage: board[language],
  timePage: time[language],
  deskPage: desk[language],
  deskComputersPage: deskComputers[language],
  optionsPage: options[language],
  ownCheckInPage: ownCheckIn[language],
  rulesPage: rules[language],
  formsPage: forms[language],
  marketingPage: marketing[language],
  autoEmailsPage: autoEmailsPage[language],
  calendarPage: calendar[language],
  feedsPage: feedsPage[language],
  flagsPage: flagsPage[language],
  testsPage: testsPage[language],
  variablesPage: variables[language],
  settingsPage: settings[language],
  startPage: start[language],
  clientsPage: clients[language],
  accountsPage: accounts[language],
  notesPage: notes[language],
  historyPage: history[language],
  joiningPage: joining[language],
  salesPage: sales[language],
  booksPage: books[language],
  monthPage: month[language],
  connectionsPage: connections[language],
  productsPage: products[language],
  substitutesPage: substitutes[language],
  exportPage: exports[language],
  favorites: favorites[language],
  groupsPage: groupsPage[language],
  partsPage: parts[language],
  practicePage: practice[language],
  readerPage: readers[language],
  reportsPage: reports[language],
  scanPage: scan[language],
  staffPayPage: staffPay[language],
  videosOfficePage: videosOffice[language],
  onlinePage: online[language],
  outagesAtWork: outagesAtWork[language],
  staffMenu: menu[language],
});
