import { expect, type Locator, type Page } from '@playwright/test';
import {
  aFutureDay,
  book,
  classOn,
  dayPlus,
  localDay,
  localTime,
  makeClient,
  makeService,
  nowMs,
  type Person,
  publishWaiver,
  soon,
} from '../worker/journeys/cast.ts';
import { codeNow, numberAt, textAt } from '../worker/studio.ts';
import { privately } from './furnished.ts';
import { type Desk, expectMenu, goTo, test, toPart } from './team.ts';
import { button } from './visitor.ts';

// What each who works there sees and does, where tests/worker/journeys speaks to the Worker alone.

const inDialog = (page: Page, name: string | RegExp) =>
  page.getByRole('dialog').getByRole('button', { name });
const heading = (page: Page, name: string | RegExp) => page.getByRole('heading', { name });
const line = (page: Page, text: string | RegExp) =>
  page.getByRole('listitem').filter({ hasText: text });

/** A photo, as a browser takes it in from a phone: of one colour, and not square. */
const FACE = {
  name: 'willa.png',
  mimeType: 'image/png',
  buffer: Buffer.from(
    'iVBORw0KGgoAAAANSUhEUgAAAEAAAAAoCAIAAADBrGu+AAAAPUlEQVR42u3PQQkAAAgEsItoFKMZ0Qw+hcEKLNP1WgQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQELhYSWGDTQQpWBwAAAABJRU5ErkJggg==',
    'base64',
  ),
};
/** A second page of the same paper, which is kept as it is rather than drawn. */
const PDF = {
  name: 'rules.pdf',
  mimeType: 'application/pdf',
  buffer: Buffer.from('%PDF-1.7\n1 0 obj\n<<>>\nendobj\n%%EOF\n'),
};
/** The one photo in there came from the server, and is the square that the browser made. */
const seesFace = (place: Locator) =>
  expect
    .poll(() => place.locator('img').evaluate((one: HTMLImageElement) => one.naturalWidth))
    .toBe(480);

/** Searches for someone. Only one may be found. */
async function pick({ page, hands }: Desk, name: string): Promise<void> {
  await hands.type(page.getByLabel('Name, email or phone'), name);
  await hands.press(button(page, 'Search'));
  await hands.press(line(page, name).getByRole('button', { name: 'Choose' }));
}

test('someone new in the team adds a second step, and the staff side opens', async ({ keys }) => {
  const { page, hands, cast, check, sitsDown } = keys;
  await sitsDown(await cast.joins('Nora', 'front_desk'), '/today');
  await expect(heading(page, 'Staff side')).toBeVisible();
  await expectMenu(page, 'client');
  await check('the staff side is closed');

  await hands.press(button(page, 'Add an authenticator app'));
  await check('an authenticator app');
  const secret = await page.locator('code').innerText();
  await hands.type(page.getByLabel('Code from the app'), codeNow(secret));
  await hands.press(button(page, 'Turn it on'));
  await expect(heading(page, 'Recovery codes')).toBeVisible();
  await check('the recovery codes');
  await hands.press(button(page, 'I have kept them'));
  await expect(heading(page, 'Today')).toBeVisible();
});

test('the desk takes in someone new, sells a pass and checks them in', async ({ desk }) => {
  const { page, hands, cast, check, sitsDown } = desk;
  const { owner, studio_id } = cast;
  const service_id = await makeService(owner, { name: 'Desk flow' });
  const starts = soon();
  const when = { day: localDay(starts), time: localTime(starts), capacity: 5 };
  await classOn(owner, { studio_id, service_id, ...when });

  await sitsDown(await cast.hires('Dana', 'front_desk'), `/today?day=${when.day}`);
  await expect(line(page, 'Desk flow')).toContainText('0 of 5 booked');
  await expectMenu(page, 'front_desk');
  await goTo(desk, 'Clients');
  await hands.press(button(page, 'Add a client'));
  await check('a new client');
  await hands.type(page.getByLabel('First name'), 'Willa');
  await hands.type(page.getByLabel('Last name'), 'Walker');
  await hands.type(page.getByLabel('Email', { exact: true }), 'willa@example.com');
  await hands.press(inDialog(page, 'Save'));
  await expect(heading(page, 'Willa Walker')).toBeVisible();
  await hands.press(button(page, 'Add a photo: Willa Walker'));
  await check('a photo');
  await page.getByLabel('Or choose a picture from this device').setInputFiles(FACE);
  await expect(button(page, 'Change the photo: Willa Walker')).toBeVisible();
  await seesFace(page.locator('main'));
  await check('a client');

  await goTo(desk, 'Desk', 'Sell');
  await pick(desk, 'Willa');
  await hands.press(button(page, 'Add Ten visits'));
  await check('what they take');
  await hands.press(button(page, 'Work out the total'));
  await hands.press(button(page, 'Cash'));
  await expect(heading(page, /^Sale \d+$/)).toBeVisible();
  await check('a sale');

  await page.goto(`/today?day=${when.day}`);
  await hands.press(button(page, /Desk flow: Who comes$/));
  await hands.press(button(page, 'Book someone'));
  await hands.type(page.getByRole('dialog').getByLabel('Name, email or phone'), 'Willa');
  await expect(inDialog(page, /^Book: Willa Walker/)).toBeVisible();
  await check('booking someone');
  await hands.press(inDialog(page, /^Book: Willa Walker/));
  await expect(line(page, 'Willa Walker')).toContainText('Booked · First visit');
  await seesFace(line(page, 'Willa Walker'));
  await check('who comes');
  await hands.press(button(page, 'Check in: Willa Walker'));
  await expect(line(page, 'Willa Walker')).toContainText('Here');
});

test('the desk takes in a walk-in without leaving the page', async ({ desk }) => {
  const { page, hands, cast, check, sitsDown } = desk;
  const { owner, studio_id } = cast;
  const service_id = await makeService(owner, { name: 'Walk flow' });
  const starts = soon();
  const when = { day: localDay(starts), time: localTime(starts), capacity: 5 };
  await classOn(owner, { studio_id, service_id, ...when });
  await sellPack(desk, await makeClient(owner, 'Packer'));

  await sitsDown(await cast.hires('Dulce', 'front_desk'), '/today');
  const search = page.getByLabel('Who is here? Name, email or phone');
  await hands.type(search, 'wes wood');
  await hands.press(button(page, 'Add wes wood as a new client'));
  await check('a new client at the desk');
  await hands.press(inDialog(page, 'Save'));
  await expect(heading(page, 'Wes Wood')).toBeVisible();
  await expect(page.getByText('No pass to use today')).toBeVisible();
  await check('a person at the desk');

  await hands.press(button(page, 'Sell a pass or product: Wes Wood'));
  await hands.press(inDialog(page, '$150.00: Ten visits'));
  await expect(inDialog(page, 'Cash')).toBeVisible();
  await check('a quick sale');
  await hands.press(inDialog(page, 'Cash'));
  await expect(page.getByRole('dialog')).toBeHidden();
  await expect(line(page, 'Ten visits')).toContainText('10 visits left');

  await hands.press(button(page, 'Book a class'));
  if (when.day !== localDay(nowMs())) {
    await hands.press(inDialog(page, 'Day after'));
  }
  await hands.press(inDialog(page, /^Book: Wes Wood, .*Walk flow/));
  await expect(button(page, /^Cancel the booking: .*Walk flow/)).toBeVisible();
  // Under an open dialog, what is typed is lost.
  await expect(page.getByRole('dialog')).toBeHidden();
  // All whom the tests hire are called West.
  await hands.type(search, 'wes woo');
  await expect(button(page, /^Check in: Wes Wood/)).toBeVisible();
  await check('who is found');
  await search.press('Enter');
  await expect(page.getByText(/^Wes Wood is here: .*Walk flow$/)).toBeVisible();
});

test('the desk answers a client from their own page', async ({ desk }) => {
  const { page, hands, cast, check, sitsDown } = desk;
  const { owner, studio_id } = cast;
  const service_id = await makeService(owner, { name: 'Page flow' });
  const starts = soon();
  const when = { day: localDay(starts), time: localTime(starts), capacity: 5 };
  const session_id = await classOn(owner, { studio_id, service_id, ...when });
  const person_id = await makeClient(owner, 'Pia', 'pia@example.com');
  await book(owner, { studio_id, session_id, person_id });

  await sitsDown(await cast.hires('Dolly', 'front_desk'), '/clients');
  await hands.type(page.getByLabel('Name, email or phone'), 'Pia');
  await hands.press(page.getByRole('link', { name: /^Pia/ }));
  // Also when they are faster than the search.
  await expect(heading(page, /^Pia/)).toBeVisible();
  await page.goBack();
  const field = page.getByLabel('Name, email or phone');
  await hands.type(field, 'Pia');
  await expect(page.getByText('1 person found')).toBeVisible();
  await hands.press(page.getByRole('link', { name: /^Pia/ }));
  await expect(heading(page, /^Pia/)).toBeVisible();
  // The list is as it was left, and one step further back is the list before the search.
  await page.goBack();
  await expect(field).toHaveValue('Pia');
  await page.goBack();
  await expect(field).toHaveValue('');
  await page.goForward();
  await expect(field).toHaveValue('Pia');
  await hands.press(page.getByRole('link', { name: /^Pia/ }));
  await expect(line(page, 'Page flow').first()).toContainText('Still to pay');
  await check('a client with something to pay');
  await hands.press(button(page, /^Check in: .*Page flow$/));
  await expect(button(page, /^Not here after all: .*Page flow$/)).toBeVisible();
  if (await button(page, /^Visits/).isVisible()) {
    await hands.press(button(page, /^Visits/));
  }
  await hands.press(page.getByRole('link', { name: 'About', exact: true }));
  await expect(heading(page, 'Details')).toBeVisible();
  await expect(button(page, /^Not here after all: .*Page flow$/)).toBeVisible();
});

test('the desk leaves a sale, and finds it again to take the money', async ({ desk }) => {
  const { page, hands, cast, check, sitsDown } = desk;
  const person = await makeClient(cast.owner, 'Lena');
  await sitsDown(await cast.hires('Dex', 'front_desk'), `/sell?person=${person}`);
  await hands.press(button(page, 'Add Ten visits'));
  await hands.press(button(page, 'Work out the total'));
  await expect(button(page, 'Cash')).toBeVisible();

  await goTo(desk, 'Money');
  await hands.press(page.getByRole('link', { name: /^Unpaid \(\d+\)$/ }));
  await expect(line(page, 'Lena')).toContainText('Not paid');
  await check('what is not paid');
  await hands.press(line(page, 'Lena').getByRole('link'));
  await hands.press(button(page, 'Cash'));
  await expect(page.getByText(/^Paid · /)).toBeVisible();

  await goTo(desk, 'Money');
  await expect(line(page, 'Lena')).toContainText('$150.00 · Paid');
  await hands.press(page.getByRole('link', { name: 'All', exact: true }));
  await hands.type(page.getByLabel('Number of the sale, or name, email or phone'), 'Lena');
  await hands.press(button(page, 'Search'));
  await expect(line(page, 'Lena')).toHaveCount(1);
  await hands.press(button(page, 'Back to the months'));
  await hands.press(page.getByRole('main').getByRole('listitem').first().getByRole('link'));
  await expect(line(page, 'Lena')).toContainText('$150.00 · Paid');
});

test('the calendar says how full a class is, and leads to who comes', async ({
  desk,
  hasTouch,
}) => {
  const { page, hands, cast, check, sitsDown } = desk;
  const { owner, studio_id } = cast;
  const service_id = await makeService(owner, { name: 'Full flow' });
  const day = localDay();
  const session_id = await classOn(owner, {
    studio_id,
    service_id,
    day,
    time: '23:45',
    capacity: 3,
  });
  await book(owner, { studio_id, session_id, person_id: await makeClient(owner, 'Gil') });
  await sitsDown(await cast.hires('Dot', 'front_desk'), '/calendar');
  const card = button(page, /Full flow/);
  // So late, it is too low for a second line. What is said tells it all.
  await expect(card).toHaveAccessibleName(/1 of 3 booked/);
  // A phone shows one day. A wide screen shows the week, with seven day heads.
  const days = page.getByRole('group', { name: /^[A-Z][a-z]+day, / });
  await expect(days).toHaveCount(hasTouch ? 1 : 7);
  const heads = page.getByRole('button', { name: /^(Mon|Tue|Wed|Thu|Fri|Sat|Sun) \d+, / });
  if (hasTouch) {
    await expect(heads).toHaveCount(0);
  } else {
    await expect(heads).toHaveCount(7);
  }
  await check('the calendar of this week');
  await hands.press(card);
  const panel = page.getByRole('complementary', { name: 'Full flow' });
  await expect(panel).toBeVisible();
  await hands.press(panel.getByRole('link', { name: 'Who comes' }));
  await expect(line(page, 'Gil')).toBeVisible();
});

test('the desk counts the cash', async ({ desk }) => {
  const { page, hands, cast, check, sitsDown } = desk;
  const { owner, studio_id } = cast;
  await sellPack(desk, await makeClient(owner, 'Cash'));
  const dora = await cast.hires('Dora', 'front_desk');
  const drawer = await owner.get('/api/v1/money/cash', { studio_id });
  const dollars = numberAt(drawer, 'expected') / 100;

  await sitsDown(dora, '/sales');
  await hands.press(page.getByRole('link', { name: 'Cash drawer' }));
  await expect(page.getByText(`By the books there should be $${dollars}.00 in it.`)).toBeVisible();
  await hands.press(button(page, 'Count the cash'));
  await hands.type(page.getByLabel('How much is in it'), String(dollars - 5));
  await hands.type(page.getByLabel('Taken out for the bank'), '100');
  await check('counting the cash');
  await hands.press(inDialog(page, 'Count the cash'));
  await expect(line(page, '$5.00 was missing')).toContainText('$100.00 went to the bank');
});

test('an instructor finds a substitute, and a manager agrees', async ({ desk }) => {
  const { page, hands, cast, check, sitsDown } = desk;
  const { owner, studio_id } = cast;
  const ivo = await cast.hires('Ivo', 'instructor');
  const uma = await cast.hires('Uma', 'instructor');
  const mina = await cast.hires('Mina', 'manager');
  const service_id = await makeService(owner, { name: 'Cover flow' });
  const person_ids = [ivo.person_id, uma.person_id];
  await owner.post('/api/v1/services/teachers/set', { service_id, person_ids });
  const day = aFutureDay();
  const when = { day, time: '18:00', capacity: 5, instructor_id: ivo.person_id };
  await classOn(owner, { studio_id, service_id, ...when });
  const rules = await owner.get('/api/v1/studios/substitute-rules', { studio_id });
  await owner.post('/api/v1/studios/substitute-rules/set', {
    studio_id,
    version: numberAt(rules, 'version'),
    rules: { needs_approval: true, warn_hours: 24 },
  });

  await sitsDown(ivo, `/calendar?day=${day}`);
  // On a phone it is away while something is open over the page.
  await expectMenu(page, 'instructor');
  await hands.press(button(page, /Cover flow/));
  const panel = page.getByRole('complementary', { name: 'Cover flow' });
  await expect(panel).toBeVisible();
  await hands.press(panel.getByRole('button', { name: 'Find a substitute' }));
  await hands.type(panel.getByLabel('Note'), 'I have a cold');
  await check('asking for a substitute');
  await hands.press(panel.getByRole('button', { name: 'Ask everyone who can' }));
  await expect(panel.getByText('1 person can give it and is asked.')).toBeVisible();

  await sitsDown(uma, '/today');
  await goTo(desk, 'Schedule', 'Substitutes');
  await expect(line(page, 'Cover flow')).toContainText('Note: I have a cold');
  await check('someone asks for a substitute');
  await hands.press(button(page, /^I can give it: Cover flow/));
  await expect(page.getByText('A manager has yet to agree.')).toBeVisible();

  await sitsDown(mina, '/substitutes');
  const give = button(page, /^Give it to Uma Reed: Cover flow/);
  await expect(give).toBeVisible();
  await check('a manager decides');
  await expectMenu(page, 'manager');
  await hands.press(give);
  await expect(page.getByText('They give the class now')).toBeVisible();

  await sitsDown(uma, `/today?day=${day}`);
  await expect(line(page, 'Cover flow')).toBeVisible();
  await sitsDown(ivo, `/today?day=${day}`);
  await expect(page.getByText('You have no sessions on this day.')).toBeVisible();
});

/** Ten visits for cash, sold over the API. */
async function sellPack({ cast }: Desk, buyer_id: string): Promise<string> {
  const { owner, studio_id, product_id } = cast;
  const sale = { studio_id, buyer_id, lines: [{ product_id }] };
  const order_id = textAt(await owner.post('/api/v1/desk/sale/start', sale), 'order_id');
  const payments = [{ with: 'cash', amount: 15_000 }];
  await owner.post('/api/v1/desk/sale/pay', { order_id, payments });
  return order_id;
}

test('a manager calls a class off and gives money back', async ({ desk }) => {
  const { page, hands, cast, check, sitsDown } = desk;
  const { owner, studio_id } = cast;
  const person_id = await makeClient(owner, 'Ned');
  const order_id = await sellPack(desk, person_id);
  const service_id = await makeService(owner, { name: 'Evening flow' });
  const day = aFutureDay();
  const when = { day, time: '19:30', capacity: 5 };
  const session_id = await classOn(owner, { studio_id, service_id, ...when });
  await book(owner, { studio_id, session_id, person_id });

  await sitsDown(await cast.hires('Mona', 'manager'), `/calendar?day=${day}`);
  await hands.press(button(page, /Evening flow/));
  const panel = page.getByRole('complementary', { name: 'Evening flow' });
  await expect(panel).toBeVisible();
  await check('a class, for a manager');
  await hands.press(panel.getByRole('button', { name: 'Cancel this one' }));
  await expect(
    panel.getByText(/One person has a place. They get an email that it is cancelled/),
  ).toBeVisible();
  await hands.type(panel.getByLabel('Reason, for staff'), 'The heating is broken');
  await check('calling a class off');
  await hands.press(panel.getByRole('button', { name: 'Cancel this one' }));
  await expect(panel).toBeVisible();
  await expect(panel.getByRole('status')).toHaveText('Saved.');
  await expect(button(page, /Evening flow/)).toContainText('Cancelled');

  await page.goto(`/sales/${order_id}`);
  await hands.press(button(page, 'Pay back: Ten visits'));
  await hands.type(page.getByLabel('How much, in USD'), '40.00');
  await hands.press(page.getByLabel('They keep it, and paid less for it'));
  await hands.type(page.getByLabel('Why'), 'The class was called off');
  await check('paying back');
  await hands.press(inDialog(page, 'Pay back'));
  await expect(line(page, '$40.00 · done')).toBeVisible();
});

/** Someone who wants news, at a studio that may send some. */
async function wantsNews({ cast }: Desk, email: string): Promise<void> {
  const { owner, studio_id } = cast;
  const street = { lines: ['12 Harbour Street'], city: 'Rockport', region: 'ME' };
  const address = { ...street, postal_code: '04856', country: 'US' };
  await owner.post('/api/v1/locations/create', { studio_id, name: 'Harbour Street', address });
  const yara = await cast.client(email);
  await yara.post('/api/v1/me/update', { given_name: 'Yara', family_name: 'Yes' });
  await yara.post('/api/v1/me/consents/set', { marketing_email: true });
}

const POST = 'Our winter workshop is open.';

/** On a phone the groups are folded. What is opened, and what is searched, is there again on the way back. */
async function findsPart({ page, hands, check }: Desk): Promise<void> {
  const hasGroups = (page.viewportSize()?.width ?? 0) < 768;
  const main = page.getByRole('main');
  const emails = main.getByRole('link', { name: 'Emails', exact: true });
  const title = (name: string) => page.getByRole('heading', { level: 1, name, exact: true });
  await page.goto('/marketing');
  const send = main.locator('summary', { hasText: 'Send' });
  if (hasGroups) {
    await expect(send).toBeVisible();
    await expect(emails).toBeHidden();
    await hands.press(send);
    await expect(page).toHaveURL(/\/marketing#send$/);
  }
  await hands.press(emails);
  await expect(title('Emails')).toBeVisible();
  await page.goBack();
  await expect(emails).toBeVisible();
  await check('a group of marketing');
  if (hasGroups) {
    await hands.press(send);
    await expect(page).toHaveURL(/\/marketing$/);
    await expect(emails).toBeHidden();
  }
  await hands.type(main.getByRole('searchbox'), 'coupons');
  await expect(main.getByText('1 page found')).toBeVisible();
  await hands.press(main.getByRole('link', { name: 'What codes brought in' }));
  await expect(title('What codes brought in')).toBeVisible();
  await page.goBack();
  await expect(main.getByRole('searchbox')).toHaveValue('coupons');
  await expect(main.getByText('1 page found')).toBeVisible();
}

async function writesPost(desk: Desk, mara: Person): Promise<void> {
  const { page, hands, check, sitsDown } = desk;
  await sitsDown(mara, '/marketing/channels');
  await expectMenu(page, 'marketer');
  await hands.press(button(page, 'Add a channel'));
  await page.getByLabel('Network').selectOption('Facebook');
  await hands.type(page.getByLabel('Name'), 'Harbour Facebook');
  await check('a new channel');
  await hands.press(inDialog(page, 'Save'));
  await expect(line(page, 'Harbour Facebook')).toBeVisible();

  await findsPart(desk);
  await page.goto('/marketing/channels');

  await toPart(desk, 'Marketing', 'Posts');
  await hands.press(button(page, 'Write a post'));
  await page.getByLabel('What kind of post').selectOption('Only text');
  await hands.type(page.getByLabel('Text', { exact: true }), POST);
  await check('writing a post');
  await hands.press(button(page, 'Save as a draft'));
  await hands.press(page.getByRole('button', { name: POST, exact: true }));
  await check('a post');
  await hands.press(button(page, 'Ask for approval'));
  await page.getByLabel('When').selectOption('At a time I choose');
  await hands.press(button(page, 'Ask for approval'));
  await expect(heading(page, 'Waits for approval')).toBeVisible();
}

test('a marketer writes a post and an email, and a manager approves both', async ({ desk }) => {
  const { page, hands, cast, check, sitsDown } = desk;
  const email = 'yara@example.com';
  await wantsNews(desk, email);
  const mara = await cast.hires('Mara', 'marketer');
  const miles = await cast.hires('Miles', 'manager');
  await writesPost(desk, mara);
  await toPart(desk, 'Marketing', 'Emails');
  await hands.press(button(page, 'Write an email'));
  await hands.type(page.getByLabel('Name'), 'Winter news');
  await hands.type(page.getByLabel('Subject'), 'Winter workshop');
  await hands.type(page.getByLabel('Text', { exact: true }), 'Hello {name}, come in.');
  await page.getByLabel('Who is it for?').selectOption('Every client');
  await check('writing an email');
  await hands.press(inDialog(page, 'Save'));
  await expect(line(page, 'Winter news')).toContainText('Draft');
  await expect(button(page, 'Approve and send: Winter news')).toBeHidden();

  await sitsDown(miles, '/marketing/posts');
  await hands.press(page.getByRole('button', { name: POST, exact: true }));
  await hands.press(button(page, 'Approve it'));
  await check('approving a post');
  await hands.press(button(page, 'Approve it'));
  await expect(heading(page, 'Waits for approval')).toBeHidden();
  // Without a time of their own it goes out a day from now.
  await page.goto(`/marketing/posts?day=${dayPlus(localDay(), 1)}`);
  await expect(page.getByRole('button').filter({ hasText: POST })).toContainText('Planned');
  await toPart(desk, 'Marketing', 'Emails');
  await hands.press(button(page, 'Approve and send: Winter news'));
  await check('approving an email');
  await hands.press(inDialog(page, 'Approve and send'));
  await expect(page.getByRole('dialog')).toBeHidden();
  // Step by step, so that a failure says whether it was approved, begun or only not delivered.
  await expect(line(page, 'Winter news')).not.toContainText('Draft');
  await expect(line(page, 'Winter news')).toContainText('Sent', { timeout: 30_000 });
  cast.mails.expect(email, 'Winter workshop', 'Hello Yara, come in.');
  await expect.poll(() => cast.mails.missing(), { timeout: 30_000 }).toEqual([]);
});

/** A computer at the desk that stays ready, as a manager sets it up. */
test('the desk stays ready: a name and a PIN, and everything else after a second step', async ({
  desk,
}) => {
  const { page, hands, cast, check, sitsDown } = desk;
  const PIN = '204918';
  const wanda = await cast.hires('Wanda', 'front_desk');
  await wanda.post('/api/v1/auth/desk/pin/set', { pin: PIN });
  await sitsDown(await cast.hires('Petra', 'manager'), '/settings/desks');
  await hands.press(button(page, 'Use this computer at the desk'));
  await check('a new desk computer');
  await hands.press(inDialog(page, 'Use this computer at the desk'));
  await expect(button(page, 'Petra')).toBeVisible();
  await expect(line(page, 'Front desk')).toContainText('This computer');
  await check('the desk computers');

  await page.goto('/today');
  await hands.press(button(page, 'Lock or switch'));
  await expect(heading(page, 'Front desk')).toBeVisible();
  await check('the lock screen');
  await hands.press(button(page, 'Wanda'));
  await hands.type(page.getByLabel('PIN of Wanda'), '204919');
  await expect(page.getByRole('alert')).toBeVisible();
  await check('a wrong PIN');
  await hands.type(page.getByLabel('PIN of Wanda'), PIN);
  await expect(button(page, 'Lock or switch')).toBeVisible();
  await expect(heading(page, 'Today')).toBeVisible();
  await check('the desk with a PIN');

  await hands.press(button(page, 'Wanda'));
  await expect(page.getByText('Wanda is at Front desk.')).toBeVisible();
  await check('the list of who is at the desk');
  await hands.press(button(page, 'Open everything'));
  await expect(page.getByRole('dialog')).toContainText('Code');
  await page.keyboard.press('Escape');
  await expect(button(page, 'Wanda')).toBeFocused();
  // It is still the same after it was turned off for the night.
  await page.reload();
  await expect(button(page, 'Wanda')).toBeVisible();
  await hands.press(button(page, 'Lock or switch'));
  await expect(button(page, 'Wanda')).toBeVisible();
});

test('someone puts what they use most on their home page', async ({ desk }) => {
  const { page, hands, cast, check, sitsDown } = desk;
  const fay = await cast.hires('Fay', 'front_desk');
  await sitsDown(fay, '/home');
  const favorites = page.getByRole('region', { name: 'Favorites' });
  await expect(favorites.getByRole('link').first()).toHaveText('Today');
  await check('the home page');

  await hands.press(button(page, 'Change favorites'));
  await hands.press(page.getByText('Team and tasks', { exact: true }));
  await check('choosing favorites');
  await hands.press(inDialog(page, 'Add: Add a task'));
  await hands.press(inDialog(page, 'Remove: Today'));
  await hands.press(inDialog(page, 'Down: Sell'));
  await expect(inDialog(page, 'Down: Sell')).toBeFocused();
  await hands.press(inDialog(page, 'Save'));
  await expect(page.getByRole('dialog')).toHaveCount(0);

  // On another computer too, because they are of the person.
  await sitsDown(fay, '/home');
  await expect(favorites.getByRole('link').first()).toHaveText('Add a client');
  await expect(favorites.getByRole('link').nth(1)).toHaveText('Sell');
  await hands.press(favorites.getByRole('link', { name: 'Add a task' }));
  await expect(page.getByRole('dialog', { name: 'Add a task' })).toBeVisible();
  await check('a task, right from the home page');
  await hands.press(inDialog(page, 'Cancel'));
  await expect(heading(page, 'Tasks')).toBeVisible();
});

/** Someone with ten visits who has booked a class today, one later, and a private session then. */
async function hasBooked(desk: Desk, day: string): Promise<Person> {
  const { owner, studio_id } = desk.cast;
  const mia = await desk.cast.client('mia@example.com');
  const { person_id } = mia;
  await mia.post('/api/v1/me/update', { given_name: 'Mia', family_name: 'Client' });
  await sellPack(desk, person_id);
  const flow = async (name: string, at: { day: string; time: string }) =>
    classOn(owner, {
      studio_id,
      service_id: await makeService(owner, { name }),
      ...at,
      capacity: 5,
    });
  const today = { day: localDay(soon()), time: localTime(soon()) };
  const session_id = await flow('Near flow', today);
  await book(owner, { studio_id, session_id, person_id });
  const early = await flow('Early flow', { day, time: '07:00' });
  await book(owner, { studio_id, session_id: early, person_id });
  await flow('Late flow', { day, time: '20:00' });
  const ian = await desk.cast.hires('Ian', 'instructor');
  await privately(desk.cast, ian.person_id, day);
  const options = await mia.get('/api/v1/appointments/options');
  await mia.post('/api/v1/appointments/book', {
    studio_id,
    appointment_option_id: textAt(options, 'items', 0, 'appointment_option_id'),
    starts_at: new Date(`${day}T15:00:00Z`).toISOString(),
  });
  return mia;
}

test('the groups of the menu fold down to their pages, in one line', async ({ desk, hasTouch }) => {
  const { page, cast, sitsDown, check } = desk;
  await sitsDown(await cast.hires('Winnie', 'manager'), '/home');
  const menu = page.getByRole('navigation', { name: 'Main menu' });
  const books = menu.getByRole('link', { name: 'Books', exact: true });
  await expect(heading(page, 'Home')).toBeVisible();
  if (hasTouch) {
    await menu.getByRole('button', { name: 'More' }).tap();
    await menu.getByRole('button', { name: 'Money: pages' }).tap();
    await check('the menu with a group open');
    await books.tap();
  } else {
    expect((await page.locator('header').boundingBox())?.height).toBeLessThan(90);
    await menu.getByRole('link', { name: 'Money', exact: true }).hover();
    await expect(books).toBeVisible();
    await check('the menu with a group open');
    await page.keyboard.press('Escape');
    await expect(books).toBeHidden();
    await menu.getByRole('link', { name: 'Schedule', exact: true }).hover();
    await expect(menu.getByRole('link', { name: 'Substitutes', exact: true })).toBeVisible();
    await menu.getByRole('link', { name: 'Money', exact: true }).hover();
    await books.click();
  }
  await expect(heading(page, 'Books')).toBeVisible();
  await expect(books).toBeHidden();
});

test('no group of the menu is out of reach, however long the names', async ({ desk, hasTouch }) => {
  test.skip(hasTouch, 'A phone has the menu under the page.');
  const { page, cast, sitsDown } = desk;
  await sitsDown(await cast.hires('Maria-Fernanda-Guadalupe', 'manager'), '/home');
  const menu = page.getByRole('navigation', { name: 'Main menu' });
  const more = menu.getByRole('button', { name: 'More' });
  await expect(heading(page, 'Home')).toBeVisible();
  for (const width of [1400, 1000, 1100, 1400]) {
    await page.setViewportSize({ width, height: 700 });
    // Between the two, the letters of the engine decide.
    if (width !== 1100) {
      await expect(more).toHaveCount(width === 1000 ? 1 : 0);
    }
    const [bar, end] = [menu.locator('> :last-child'), menu.locator('+ div')];
    await expect
      .poll(async () => {
        const [last, name] = [await bar.boundingBox(), await end.boundingBox()];
        return last !== null && name !== null && last.x + last.width <= name.x;
      }, `${width}`)
      .toBe(true);
  }
});

test('the keyboard opens a group of the menu by its arrow', async ({ keys }) => {
  const { page, hands, cast, sitsDown } = keys;
  await sitsDown(await cast.hires('Wade', 'manager'), '/home');
  await goTo(keys, 'Money', 'Books');
  await goTo(keys, 'Schedule', 'Substitutes');
  await hands.press(page.getByRole('link', { name: 'Home', exact: true }).first());
  await expect(heading(page, 'Home')).toBeVisible();
});

test('the desk scans a form that was signed on paper, and opens it again', async ({ desk }) => {
  const { page, hands, cast, check, sitsDown } = desk;
  const { owner, studio_id } = cast;
  const service_id = await makeService(owner, { name: 'Paper flow' });
  await publishWaiver(cast, service_id, 'House rules');
  const starts = soon();
  const when = { day: localDay(starts), time: localTime(starts), capacity: 5 };
  const session_id = await classOn(owner, { studio_id, service_id, ...when });
  const percy = await makeClient(owner, 'Percy');
  await book(owner, { studio_id, session_id, person_id: percy });

  await sitsDown(await cast.hires('Gwen', 'front_desk'), `/today?person=${percy}`);
  const toSign = line(page, 'Form to sign: House rules');
  await expect(toSign).toBeVisible();
  await hands.press(toSign.getByRole('button', { name: 'Scan the paper: House rules' }));
  const dialog = page.getByRole('dialog');
  const pictures = dialog.getByLabel('Or choose pictures or PDFs from this device');
  await pictures.setInputFiles([FACE, PDF]);
  await expect(dialog.getByText('Page 2', { exact: true })).toBeVisible();
  await expect(dialog.getByText('rules.pdf', { exact: true })).toBeVisible();
  await expect
    .poll(() => dialog.locator('canvas').evaluate((one: HTMLCanvasElement) => one.width))
    .toBe(64);
  await check('a paper that is scanned');
  await hands.press(inDialog(page, 'Keep 2 pages: House rules'));
  await expect(dialog).toBeHidden();
  await expect(toSign).toBeHidden();

  await page.goto(`/clients/${percy}`);
  await expect(heading(page, /^Percy/)).toBeVisible();
  if (await button(page, /^Visits/).isVisible()) {
    await hands.press(button(page, /^Visits/));
  }
  await hands.press(page.getByRole('link', { name: 'About', exact: true }));
  await expect(heading(page, 'Details')).toBeVisible();
  await expect(line(page, 'House rules')).toContainText('2 pages');
  await hands.press(button(page, 'Open: House rules'));
  const signed = page.getByRole('dialog');
  await expect(signed).toContainText('I agree to take part safely.');
  const first = signed.getByRole('img', { name: 'Page 1 of 2', exact: true });
  await expect.poll(() => first.evaluate((one: HTMLImageElement) => one.naturalWidth)).toBe(64);
  await expect(signed.getByRole('link', { name: /Page 2 of 2/ })).toBeVisible();
  await check('a signed form that is open');
  await hands.press(inDialog(page, 'Close'));
  await expect(signed).toBeHidden();
});

// Last, because from then on the studio has private sessions.
test('a client changes a class, moves a session, and sees what a late cancel costs', async ({
  keys,
}) => {
  const { page, hands, cast, check, sitsDown } = keys;
  const day = aFutureDay();
  const mia = await hasBooked(keys, day);
  await sitsDown(mia, '/bookings');

  await hands.press(button(page, 'Change class: Early flow'));
  const fits = inDialog(page, /^Choose: Late flow/);
  const earlier = inDialog(page, 'Earlier week');
  await expect(fits).toBeVisible();
  const place = await earlier.boundingBox();
  await hands.press(inDialog(page, 'Later week'));
  await expect(fits).toBeHidden();
  expect(await earlier.boundingBox(), 'nothing moves from under the finger').toEqual(place);
  await hands.press(earlier);
  await expect(fits).toBeVisible();
  await check('the classes that fit');
  await hands.press(inDialog(page, /^Choose: Late flow/));
  const sure = page.getByRole('group', { name: 'Is this right?' });
  await expect(sure).toContainText(/NowEarly flow, .*7:00.AMNewLate flow, .*8:00.PM/);
  await expect(sure).toContainText('The change costs nothing if you make it until');
  await check('before a class is changed');
  await hands.press(inDialog(page, 'Change class'));
  await expect(line(page, 'Late flow')).toContainText('Booked');
  await expect(line(page, 'Early flow')).toBeHidden();

  await hands.press(button(page, /^Move it: Alone/));
  const times = inDialog(page, /^\d+:\d\d.[AP]M, /);
  await expect(times.first()).toBeVisible();
  await hands.press(times.first());
  await expect(sure).toContainText(/Now.*New/);
  await check('before a session is moved');
  await hands.press(inDialog(page, 'Move it'));
  await expect(page.getByRole('dialog')).toBeHidden();

  await hands.press(button(page, 'Cancel it: Near flow'));
  await expect(page.getByRole('dialog')).toContainText(
    'It is too late to cancel for free. The visit is used up.',
  );
  await check('before a late cancel');
  await hands.press(inDialog(page, 'Cancel it'));
  const gone = 'Cancelled late · The visit was used up';
  await expect(line(page, 'Near flow')).toContainText(gone);
  await expect(button(page, 'Cancel it: Near flow')).toBeHidden();
  await check('the bookings, after a late cancel');

  await sitsDown(await cast.hires('Dick', 'front_desk'), `/clients/${mia.person_id}`);
  // It stands under today as well, without what it cost.
  await expect(line(page, 'Near flow').filter({ hasText: gone })).toBeVisible();
  await page.goto(`/today?day=${day}`);
  await hands.press(button(page, /Late flow: Who comes$/));
  await hands.press(button(page, 'More: Mia Client'));
  await hands.press(inDialog(page, 'Change the class'));
  await expect(page.getByRole('dialog').getByRole('status')).toContainText(/Now.*Late flow.*New/);
  await check('the desk changes a class');
  await page.getByLabel('New class').selectOption({ label: '7:00 AM Early flow · 0 of 5 booked' });
  await hands.press(inDialog(page, 'Change the class'));
  await expect(page.getByText('Nobody has booked yet.')).toBeVisible();
});
