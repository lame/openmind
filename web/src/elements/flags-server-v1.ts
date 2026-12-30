import { type FlagRules, openFlagRules, type ServerAsking } from './flags-server.ts';
import { running } from './running.ts';

/**
 * What the server of a website imports to decide flags itself. It is a copy of this file, because
 * most servers can't import from an address. What would break a site goes into a v2.
 */
const around = {
  ...running,
  // The other clock stands still while a computer sleeps, and a server can run for months.
  // eslint-disable-next-line no-restricted-syntax -- a server has no page whose clock could be used
  now: () => Date.now(),
  warn: (text: string) => {
    console.warn(text);
  },
};

const open = (asking: ServerAsking): FlagRules => openFlagRules(asking, around);

export { open as openFlagRules };
