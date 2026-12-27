// @vitest-environment happy-dom
import { act, cleanup, render, screen } from '@testing-library/react';
import { type ReactNode, Suspense } from 'react';
import { afterEach, expect, it, vi } from 'vitest';

afterEach(cleanup);

it('waits for the texts of one part, and loads no other', async () => {
  // As when the page is opened, not as the other tests find it.
  vi.resetModules();
  const loaded: string[] = [];
  vi.doMock('./staff.ts?only=es', async (original) => {
    loaded.push('staff');
    return original();
  });
  const { LanguageProvider, useMessages } = await import('./context.ts');
  const { loadTexts } = await import('./messages.ts');
  const Client = () => <p>{useMessages().save}</p>;
  const Staff = () => <p>{useMessages().boardPage.title}</p>;
  const show = (inside: ReactNode) => (
    <LanguageProvider value="es">
      <Suspense fallback={<p>…</p>}>{inside}</Suspense>
    </LanguageProvider>
  );
  const { rerender } = render(show(null));
  await act(async () => {
    rerender(show(<Client />));
    await loadTexts('es');
  });
  expect(await screen.findByText('Guardar')).toBeTruthy();
  expect(loaded).toEqual([]);
  await act(async () => {
    rerender(show(<Staff />));
    await loadTexts('es', 'staff');
  });
  expect(await screen.findByText('Tareas')).toBeTruthy();
  expect(loaded).toEqual(['staff']);
});
