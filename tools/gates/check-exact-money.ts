import { inexactMoney } from './exact-money.ts';
import { report, trackedFiles } from './files.ts';

report('check-exact-money', inexactMoney(trackedFiles()));
