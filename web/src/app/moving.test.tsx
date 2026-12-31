// @vitest-environment happy-dom
import { createMemoryHistory } from '@tanstack/react-router';
import { act, cleanup, render, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { ana, device, harbour, open, refused, server } from '../testing/screen.tsx';
import { App } from './app.tsx';

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

it('leads to the same page at the new address, once, for many answers', async () => {
  const moved = refused('moved', [], { address: 'https://new.example' });
  const { send } = server({
    '/api/instance': moved,
    '/api/v1/me': moved,
    '/api/v1/people/one': moved,
  });
  let requests = 0;
  const left: string[] = [];
  const history = createMemoryHistory({
    initialEntries: ['/clients/per_1?show=blocked#top'],
  });
  render(
    <App
      send={(path, request) => {
        requests += 1;
        return send(path, request);
      }}
      language="en"
      platform={{ ...device, leave: (to) => void left.push(to) }}
      history={history}
    />,
  );
  await waitFor(() => {
    expect(left).toEqual(['https://new.example/clients/per_1?show=blocked#top']);
  });
  await waitFor(() => {
    expect(requests).toBeGreaterThan(1);
  });
  expect(left).toEqual(['https://new.example/clients/per_1?show=blocked#top']);
  const link = await screen.findByRole('link', { name: 'https://new.example' });
  expect(link.getAttribute('href')).toBe('https://new.example/clients/per_1?show=blocked#top');
});

it('takes along what leaves the address as soon as the page is opened', async () => {
  const left: string[] = [];
  open(
    '/prices?utm_campaign=spring&discount=SPRING10',
    { '/api/instance': refused('moved', [], { address: 'https://new.example' }) },
    { leave: (to) => void left.push(to) },
  );
  await waitFor(() => {
    expect(left).toEqual(['https://new.example/prices?utm_campaign=spring&discount=SPRING10']);
  });
});

it('never follows an address that is no plain https origin, or the own one', async () => {
  for (const address of [
    'javascript:alert(1)',
    'https://user@new.example',
    'https://new.example/x',
    'https://studio.example',
  ]) {
    const left: string[] = [];
    open(
      '/clients/per_1',
      { '/api/instance': refused('moved', [], { address }) },
      { leave: (to) => void left.push(to) },
    );
    expect(await screen.findByRole('heading', { name: 'This studio has moved' })).toBeTruthy();
    expect(screen.getByText(address)).toBeTruthy();
    expect(screen.queryByRole('link', { name: address })).toBeNull();
    expect(left).toEqual([]);
    cleanup();
  }
});

it('says the studio is moving in the old line when it comes while the app is shown', async () => {
  const told: (() => void)[] = [];
  const listen = (onChange: () => void) => {
    told.push(onChange);
    return () => undefined;
  };
  open(
    '/account',
    {
      '/api/v1/me': ana,
      '/api/instance': [harbour, refused('moving')],
    },
    { listen },
  );
  expect(await screen.findByRole('link', { name: 'Your account' })).toBeTruthy();
  await act(async () => {
    told.at(-1)?.();
    await new Promise((done) => setTimeout(done, 20));
  });
  expect(await screen.findByText(/moving right now/)).toBeTruthy();
});

it('says the studio is moving, looks again, and shows the app when it is back', async () => {
  vi.useFakeTimers();
  const history = createMemoryHistory({ initialEntries: ['/prices?studio=stu_1#top'] });
  const { send } = server({ '/api/instance': [refused('moving'), harbour] });
  render(<App send={send} language="en" platform={device} history={history} />);
  await act(async () => {
    await vi.advanceTimersByTimeAsync(0);
  });
  expect(screen.getByRole('heading', { name: 'This studio is moving to a new home' })).toBeTruthy();
  expect(screen.getByRole('status').textContent).toContain('It is back within the hour');
  expect(history.location.href).toBe('/prices?studio=stu_1#top');
  await act(async () => {
    await Promise.resolve();
  });
  await act(async () => {
    await vi.advanceTimersByTimeAsync(30_000);
  });
  expect(screen.getByRole('link', { name: 'Harbour Yoga' })).toBeTruthy();
  expect(history.location.href).toBe('/prices?studio=stu_1#top');
});
