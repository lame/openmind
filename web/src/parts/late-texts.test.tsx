// @vitest-environment happy-dom
import { act, cleanup, render, screen } from '@testing-library/react';
import { type ReactNode, Suspense, useEffect } from 'react';
import { afterEach, expect, it, vi } from 'vitest';

afterEach(cleanup);

it('waits for the texts of one part, and loads no other', async () => {
  // As when the page is opened, not as the other tests find it.
  vi.resetModules();
  const wrong = vi.fn();
  const loaded: string[] = [];
  vi.doMock('../i18n/staff.ts?only=es', async (original) => {
    loaded.push('staff');
    return original();
  });
  const { LanguageProvider, useMessages } = await import('../i18n/context.ts');
  const { loadTexts } = await import('../i18n/messages.ts');
  const Client = () => <p>{useMessages().save}</p>;
  const seen: string[] = [];
  // What comes after the texts must still be counted right once they are there.
  const Staff = () => {
    const { title } = useMessages().boardPage;
    useEffect(() => {
      seen.push(title);
    }, [title]);
    return <p>{title}</p>;
  };
  const show = (inside: ReactNode) => (
    <LanguageProvider value="es">
      <Suspense fallback={<p>…</p>}>{inside}</Suspense>
    </LanguageProvider>
  );
  const { rerender } = render(show(null), { onRecoverableError: wrong });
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
  expect(seen).toEqual(['Tareas']);
  expect(wrong).not.toHaveBeenCalled();
});

it('asks once for texts that do not come, says so, and asks again only when told', async () => {
  vi.resetModules();
  let asked = 0;
  vi.doMock('../i18n/staff.ts?only=en', () => {
    asked += 1;
    throw new Error('gone');
  });
  vi.spyOn(console, 'error').mockImplementation(() => undefined);
  const { LanguageProvider, useMessages } = await import('../i18n/context.ts');
  const { loadTexts } = await import('../i18n/messages.ts');
  const { Guard } = await import('../ui/not-loaded.tsx');
  await loadTexts('en');
  const Staff = () => <p>{useMessages().boardPage.title}</p>;
  await act(async () => {
    render(
      <LanguageProvider value="en">
        <Guard instead={() => <p>Nothing came</p>}>
          <Suspense fallback={<p>…</p>}>
            <Staff />
          </Suspense>
        </Guard>
      </LanguageProvider>,
    );
    await Promise.resolve();
  });
  expect(await screen.findByText('Nothing came')).toBeTruthy();
  await new Promise((later) => setTimeout(later, 50));
  expect(asked).toBe(1);
  await expect(loadTexts('en', 'staff')).rejects.toThrow('did not load');
  vi.restoreAllMocks();
});
