import { photos } from './texts/photos.ts';
import { account } from './texts/account.ts';
import { booking } from './texts/booking.ts';
import { codesPage } from './texts/codes.ts';
import { courses } from './texts/courses.ts';
import { credit } from './texts/credit.ts';
import { discounts } from './texts/discounts.ts';
import { emailsPage } from './texts/emails.ts';
import { filled } from './texts/filled.ts';
import { erasing } from './texts/erasing.ts';
import { general } from './texts/general.ts';
import { here } from './texts/here.ts';
import { held } from './texts/held.ts';
import { fitting, problems, wrongFields } from './texts/problems.ts';
import { programs } from './texts/programs.ts';
import { referralsPage } from './texts/referrals.ts';
import { schedule } from './texts/schedule.ts';
import { letterPage } from './texts/letter.ts';
import { outages } from './texts/outages.ts';
import { openId } from './texts/openid.ts';
import { owned, pay, shop } from './texts/shop.ts';
import { signIn } from './texts/sign-in.ts';
import { websites } from './texts/websites.ts';
import { texts } from './texts/texts.ts';
import { videos } from './texts/videos.ts';
import { webinars } from './texts/webinars.ts';
import type { AppLanguage } from './language.ts';

/** What everyone reads. It is loaded with every page, so what only the staff see belongs in the other one. */
export const client = (language: AppLanguage) => ({
  ...general[language],
  problems: problems[language],
  wrongFields: wrongFields[language],
  fitting: fitting[language],
  signInPage: signIn[language],
  accountPage: account[language],
  photos: photos[language],
  erasingPage: erasing[language],
  programsPage: programs[language],
  websitesPage: websites[language],
  openIdPage: openId[language],
  bookingPage: booking[language],
  filledPage: filled[language],
  coursesPage: courses[language],
  schedulePage: schedule[language],
  emailsPage: emailsPage[language],
  letterPage: letterPage[language],
  codesPage: codesPage[language],
  referralsPage: referralsPage[language],
  shopPage: shop[language],
  creditPage: credit[language],
  discountsPage: discounts[language],
  herePage: here[language],
  heldPage: held[language],
  payPage: pay[language],
  outages: outages[language],
  ownedPage: owned[language],
  textsPage: texts[language],
  videosPage: videos[language],
  webinarsPage: webinars[language],
});
