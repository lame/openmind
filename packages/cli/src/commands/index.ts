import type { Command } from '../command.ts';
import { auth } from './auth.ts';
import { checkSite } from './check-site.ts';
import { look } from './look.ts';

/** Every command that is not made from an action of Openmind. A new one gets a line here. */
export const COMMANDS: readonly Command[] = [...auth, ...look, checkSite];
