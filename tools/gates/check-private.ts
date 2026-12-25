import { report, trackedFiles } from './files.ts';
import { privateData } from './private.ts';

report('check-private', privateData(trackedFiles()));
