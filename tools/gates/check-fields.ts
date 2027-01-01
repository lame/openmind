import { readFileSync } from 'node:fs';
import { blankFields, LIST, uncheckedForms, unlisted, untoldFields } from './fields.ts';
import { report, trackedFiles } from './files.ts';

const files = trackedFiles();
const found = [
  ...untoldFields(readFileSync('generated/openapi.json', 'utf8')),
  ...blankFields(files),
  ...uncheckedForms(files),
];
report('check-fields', unlisted(found, readFileSync(LIST, 'utf8')));
