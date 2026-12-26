import { weakCryptography } from './cryptography.ts';
import { report, trackedFiles } from './files.ts';

report('check-cryptography', weakCryptography(trackedFiles()));
