import { expect } from '@playwright/test';
import { test } from './studio.ts';
import { button, type Visitor, visitor } from './visitor.ts';

// What a client sees and does, where tests/worker/journeys speaks to the Worker alone. Each screen on
// the way is checked for accessibility too.

const PAID = 'It is paid. Thank you!';

/** From the address to the code in the mail. */
async function signIn({ page, hands, studio, email, check }: Visitor): Promise<void> {
  await hands.type(page.getByLabel('Email'), email);
  await hands.press(button(page, 'Email me a code'));
  const code = page.getByLabel('Code');
  await expect(code, 'the next field is ready to type in').toBeFocused();
  await check('the code');
  await hands.type(code, await studio.codeFor(email));
  await hands.press(button(page, 'Continue'));
}

async function sayName({ page, hands, check }: Visitor, given: string): Promise<void> {
  await expect(page.getByText('What should we call you?')).toBeVisible();
  await check('the name');
  await hands.type(page.getByLabel('First name'), given);
  await hands.type(page.getByLabel('Last name'), 'Client');
  await hands.press(button(page, 'Continue'));
}

async function payWith({ page, hands }: Visitor, card: string): Promise<void> {
  await hands.type(page.getByLabel('Card number'), card);
  await hands.press(button(page, 'Pay $150.00'));
}

async function openClass({ page, hands, studio, check }: Visitor): Promise<void> {
  await page.goto(`/?day=${studio.day}`);
  const flow = button(page, /Morning flow/);
  await expect(flow).toBeVisible();
  await check('the week');
  await hands.press(flow);
  await expect(page.getByRole('dialog', { name: 'Morning flow' })).toBeVisible();
}

test('someone new books a class and pays for it', async ({ page, keys, studio, hasTouch }) => {
  const clio = visitor({ page, studio, hasTouch }, keys, 'clio@example.com');
  const { check } = clio;
  await openClass(clio);
  await check('a class, for a visitor');
  await signIn(clio);
  await sayName(clio, 'Clio');
  await expect(button(page, 'Keep my place and pay')).toBeVisible();
  await check('a class, before it is booked');
  await keys.press(button(page, 'Keep my place and pay'));
  await expect(button(page, 'Buy Ten visits')).toBeVisible();
  await check('a class, while its place is kept');
  await keys.press(button(page, 'Buy Ten visits'));
  await expect(page.getByLabel('Card number')).toBeVisible();
  await check('paying');
  await payWith(clio, '4000 0000 0000 0002');
  await expect(page.getByRole('alert').first()).toBeVisible();
  await check('paying, after a declined card');
  await payWith(clio, '4242 4242 4242 4242');
  await expect(page.getByText(PAID)).toBeVisible();
  await expect(page.getByText('Your place is booked.')).toBeVisible();
  await check('paid');
  await keys.press(page.getByRole('link', { name: 'My bookings' }));
  await expect(page.getByRole('heading', { name: 'Your bookings' })).toBeVisible();
  await expect(page.getByText(/Morning flow/)).toBeVisible();
  await check('the bookings');
  await page.goto(`/here?studio=${studio.id}`);
  await expect(
    page.getByText(/There is nothing here that you can check in to right now\./),
  ).toBeVisible();
  await check('checking in, from the tag at the desk');
});

test('the keyboard passes the menu, opens a class and comes back', async ({
  page,
  keys,
  studio,
  hasTouch,
}) => {
  test.skip(hasTouch, 'a phone has no Tab key');
  await page.goto(`/?day=${studio.day}`);
  await expect(button(page, /Morning flow/)).toBeVisible();
  await keys.press(page.getByRole('link', { name: 'Skip to the page' }));
  await expect(page.getByRole('heading', { level: 1 })).toBeFocused();
  await keys.press(button(page, /Morning flow/));
  const dialog = page.getByRole('dialog', { name: 'Morning flow' });
  await expect(dialog).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await expect(button(page, /Morning flow/)).toBeFocused();
});

test('a client buys visits, books with one and cancels', async ({
  page,
  hands,
  studio,
  hasTouch,
}) => {
  const ben = visitor({ page, studio, hasTouch }, hands, 'ben@example.com');
  await page.goto('/prices');
  await hands.press(page.getByRole('link', { name: /^Sign in to buy/ }));
  await expect(page.getByLabel('Email')).toBeVisible();
  await ben.check('signing in');
  await signIn(ben);
  await sayName(ben, 'Ben');
  await expect(button(page, 'Buy Ten visits')).toBeVisible();
  await ben.check('the prices');
  await hands.press(button(page, 'Buy Ten visits'));
  await payWith(ben, '4000 0025 0000 3155');
  await expect(page.getByRole('dialog', { name: 'A made-up bank' })).toBeVisible();
  await ben.check('the bank asks');
  await hands.press(button(page, 'Yes, it is me'));
  await expect(page.getByText(PAID)).toBeVisible();

  await openClass(ben);
  await hands.press(button(page, 'Book'));
  await hands.press(page.getByRole('link', { name: 'See your bookings' }));
  await hands.press(button(page, /^Cancel it/));
  await ben.check('cancelling');
  await hands.press(page.getByRole('dialog').getByRole('button', { name: /^Cancel it/ }));
  await expect(page.getByText('Nothing is booked.')).toBeVisible();
});

test('the owner stops half way, signs in again with a second step, and goes on', async ({
  page,
  hands,
  studio,
  hasTouch,
}) => {
  const { email, nextCode, cookie } = studio.owner;
  const ana = visitor({ page, studio, hasTouch }, hands, email);
  const [name = '', value = ''] = cookie().split(/=(.*)/s);
  const secret = { name, value, url: studio.origin, secure: true, httpOnly: true };
  await page.context().addCookies([secret]);
  await page.goto('/settings/products');
  await hands.press(button(page, 'Add something to sell'));
  await page.getByLabel('What it is').selectOption('retail');
  await ana.check('the first step of something to sell');
  await hands.type(page.getByLabel('Name', { exact: true }), 'Cork mat');
  await hands.press(button(page, 'Next'));
  await expect(page.getByRole('heading', { name: 'Step 2 of 3: Price and terms' })).toBeFocused();
  await hands.type(page.getByLabel('Price, in USD'), '48');
  await ana.check('the second step of something to sell');
  await hands.press(button(page, 'Go on later'));
  await expect(page.getByRole('dialog')).toHaveCount(0);

  // Another device knows nothing of this one.
  await page.context().clearCookies();
  await page.goto('/sign-in');
  await hands.type(page.getByLabel('Email'), email);
  await hands.press(button(page, 'Email me a code'));
  const code = page.getByLabel('Code');
  await hands.type(code, '0000 0000');
  await hands.press(button(page, 'Continue'));
  await expect(page.getByRole('alert')).toBeVisible();
  await ana.check('a wrong code');
  await hands.type(code, await studio.codeFor(email));
  await hands.press(button(page, 'Continue'));
  const second = page.getByLabel('Code from your authenticator app');
  await expect(second).toBeVisible();
  await ana.check('the second step');
  await hands.type(second, nextCode());
  await hands.press(button(page, 'Continue'));
  // Whoever leads and came for nothing in particular sees what waits for them.
  await expect(page.getByRole('heading', { name: 'Home', level: 1 })).toBeVisible();
  await page.goto(`/today?day=${studio.day}`);
  await expect(page.getByRole('button', { name: /Morning flow: Who comes/ })).toBeVisible();
  await ana.check('today');

  await page.goto('/home');
  await expect(page.getByRole('link', { name: 'Something new to sell' })).toBeVisible();
  await ana.check('home');
  await hands.press(page.getByRole('link', { name: 'Something new to sell' }));
  await expect(page.getByText(/You began this/)).toBeVisible();
  await expect(page.getByLabel('Price, in USD')).toHaveValue('48');
  await hands.press(button(page, 'Next'));
  await hands.press(page.getByRole('dialog').getByRole('button', { name: 'Save' }));
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(page.getByText('Cork mat')).toBeVisible();
  await page.goto('/home');
  await expect(page.getByRole('heading', { name: 'Favorites' })).toBeVisible();
  await expect(page.getByText('Started and not finished')).toHaveCount(0);
});
