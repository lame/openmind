// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { isMeant } from '../domain/find.ts';
import { parts } from '../i18n/texts/parts.ts';
import { flagHub, heading as flag } from '../testing/harbour-flags.ts';
import { open } from '../testing/screen.tsx';

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

/** As on a phone. */
const narrow = () => {
  const real = window.matchMedia.bind(window);
  vi.spyOn(window, 'matchMedia').mockImplementation((query) =>
    Object.defineProperty(real(query), 'matches', { value: query.includes('max-width') }),
  );
};

const search = async (words: string) => {
  const line = await screen.findByRole('searchbox', { name: 'Find something in marketing' });
  fireEvent.change(line, { target: { value: words } });
  return line;
};
const linksIn = (place: HTMLElement) =>
  within(place)
    .queryAllByRole('link')
    .map((one) => one.textContent);

const onPage = () => within(screen.getByRole('main'));

it('lists the parts of marketing in their groups, each with what it is for', async () => {
  open('/marketing', flagHub([]));
  const group = within(await screen.findByRole('region', { name: 'Try out' }));
  expect(group.getAllByRole('link').map((one) => one.textContent)).toEqual([
    'A/B tests',
    'Flags',
    'Segments',
    'Metrics',
  ]);
  expect(group.getByText('What a test counts')).toBeTruthy();
});

it('leads to what belongs together, and back', async () => {
  open('/marketing/segments', flagHub([]));
  await screen.findByRole('heading', { level: 1, name: 'Segments' });
  const beside = within(await screen.findByRole('navigation', { name: 'More under "Try out"' }));
  expect(beside.getByRole('link', { name: 'Segments' }).getAttribute('aria-current')).toBe('page');
  fireEvent.click(beside.getByRole('link', { name: 'Metrics' }));
  await screen.findByRole('heading', { level: 1, name: 'Metrics' });
  fireEvent.click(onPage().getByRole('link', { name: 'Marketing' }));
  expect(await screen.findByRole('region', { name: 'Plan' })).toBeTruthy();
});

it('leads back from one flag to all flags, also when there is no such flag', async () => {
  open('/marketing/flags/gone', flagHub([]));
  await screen.findByRole('heading', { level: 1, name: 'Flags' });
  const back = onPage().getByRole('link', { name: 'Flags' });
  expect(back.getAttribute('href')).toBe('/marketing/flags');
  expect(back.getAttribute('aria-current')).toBeNull();
});

it('goes to the name of the flag that one opens, and names the window after it', async () => {
  open('/marketing/flags', flagHub([flag]));
  fireEvent.click(await screen.findByRole('link', { name: flag.name }));
  const title = await screen.findByRole('heading', { level: 1, name: flag.name });
  await waitFor(() => {
    expect(document.activeElement).toBe(title);
  });
  expect(screen.getAllByRole('heading', { level: 1 })).toHaveLength(1);
  expect(document.title).toBe(`${flag.name} · Flags · Marketing · Harbour Yoga`);
});

it('says so where someone may change nothing', async () => {
  open('/settings', flagHub([]));
  expect(await screen.findByText('There is nothing here that you may change.')).toBeTruthy();
});

it('finds a part by its name, by what it is for and by other words, in all groups', async () => {
  open('/marketing', flagHub([]));
  await search('discount');
  expect(linksIn(screen.getByRole('region', { name: 'Offers' }))).toEqual([
    'What codes brought in',
  ]);
  expect(screen.queryByRole('region', { name: 'Plan' })).toBeNull();
  expect(screen.getByText('1 page found')).toBeTruthy();
  await search('newsletter');
  expect(linksIn(screen.getByRole('region', { name: 'Send' }))).toEqual(['Emails']);
  await search('zzz');
  expect(screen.getByText('Nothing found for "zzz". Try another word.')).toBeTruthy();
  await search(' ');
  expect(screen.getAllByRole('region')).toHaveLength(4);
});

it('shows only the groups on a phone, and opens the one that the address names', async () => {
  narrow();
  const scrolls = vi.spyOn(Element.prototype, 'scrollIntoView');
  open('/marketing#trying', flagHub([]));
  await screen.findByRole('heading', { level: 2, name: 'Try out' });
  const folded = [...document.querySelectorAll('details')];
  expect(folded.map(({ id }) => id)).toEqual(['plan', 'send', 'offers', 'trying']);
  await waitFor(() => {
    expect(folded.map((one) => one.open)).toEqual([false, false, false, true]);
  });
  scrolls.mockClear();
  const line = await search('feed');
  line.focus();
  await search('');
  expect(document.querySelector<HTMLDetailsElement>('#trying')?.open).toBe(true);
  expect(scrolls).not.toHaveBeenCalled();
});

it('leads back to the group that it came from, and searches the folded ones too', async () => {
  narrow();
  open('/marketing/segments', flagHub([]));
  await screen.findByRole('heading', { level: 1, name: 'Segments' });
  const back = onPage().getByRole('link', { name: 'Marketing' });
  expect(back.getAttribute('href')).toBe('/marketing#trying');
  fireEvent.click(back);
  await waitFor(() => {
    expect(document.querySelector<HTMLDetailsElement>('#trying')?.open).toBe(true);
  });
  await search('picture');
  expect(document.querySelector('details')).toBeNull();
  expect(screen.getByRole('link', { name: 'Pictures and videos' })).toBeTruthy();
});

it.each([
  ['en', 'gift card', 'settings-products'],
  ['en', 'coupons', 'settings-products'],
  ['en', 'fees', 'settings-rules'],
  ['en', 'card readers', 'settings-payments'],
  ['en', 'EMAIL_FROM', 'settings-variables'],
  ['en', 'AI', 'settings-programs'],
  ['en', 'newsletters', 'marketing-emails'],
  ['en', 'referrals', 'marketing-friends'],
  ['en', 'price', 'settings-products'],
  ['en', 'reminder', 'settings-rules'],
  ['en', 'trial', 'settings-products'],
  ['es', 'recordatorio', 'settings-texts'],
  ['es', 'tarjeta de regalo', 'settings-products'],
  ['es', 'cargos', 'settings-rules'],
  ['es', 'IA', 'settings-programs'],
  ['es', 'boletines', 'marketing-emails'],
  ['es', 'experimentos', 'marketing-tests'],
] as const)('knows in %s what people mean by "%s"', (language, typed, part) => {
  const { about, also } = parts[language];
  const found = Object.entries(about).filter(([key, text]) =>
    isMeant(typed, [text, also[key] ?? '']),
  );
  expect(found.map(([key]) => key)).toContain(part);
  // So few that one sees at once which it is.
  expect(found.length).toBeLessThan(4);
});

it('opens the only one with Enter, and goes to the first of several', async () => {
  open('/marketing', flagHub([]));
  const line = await search('flag');
  fireEvent.keyDown(line, { key: 'Enter' });
  expect(document.activeElement).toBe(screen.getAllByRole('link', { name: 'Flags' })[0]);
  await search('newsletter');
  fireEvent.keyDown(line, { key: 'Enter' });
  expect(await screen.findByRole('heading', { level: 1, name: 'Emails' })).toBeTruthy();
});

it('finds all of a group by its name only where nothing else fits', async () => {
  open('/marketing', flagHub([]));
  await search('offer');
  expect(linksIn(screen.getByRole('region', { name: 'Offers' }))).toHaveLength(2);
});

it('says where else something is, if this person may go there', async () => {
  open('/marketing', flagHub([]));
  await search('password');
  expect(linksIn(await screen.findByRole('region', { name: 'Elsewhere' }))).toEqual([
    'Your account',
  ]);
  expect(screen.getByText('1 page found')).toBeTruthy();
  // Who may not hire does not hear of the page for it.
  await search('permission');
  expect(screen.queryByRole('region', { name: 'Elsewhere' })).toBeNull();
});
