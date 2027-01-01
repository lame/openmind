import { expect, it } from 'vitest';
import { at } from '../studio.ts';
import type { Cast } from './cast.ts';

export function newStaffJourney(get: () => Cast): void {
  it('is only a client until a second factor is added, and then gets in', async () => {
    const manager = await get().joins('Nora', 'manager');
    const before = await manager.get('/api/v1/me');
    expect(at(before, ['needs_second_factor'])).toBe(true);
    expect(at(before, ['roles'])).toEqual([]);
    expect(await manager.refused('/api/v1/people')).toBe('needs_second_factor');
    await manager.get('/api/v1/auth/sessions');

    await manager.strong();
    const after = await manager.get('/api/v1/me');
    expect(at(after, ['needs_second_factor'])).toBe(false);
    expect(at(after, ['roles', 0, 'role', 'role'])).toBe('manager');
    await manager.get('/api/v1/people');
    const only = await manager.refused('/api/v1/auth/authenticator/remove', {});
    expect(only).toBe('last_second_factor');
  });
}
