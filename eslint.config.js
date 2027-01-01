// Why each limit: docs/design/11-quality-gates.md
import comments from '@eslint-community/eslint-plugin-eslint-comments/configs';
import a11y from 'eslint-plugin-jsx-a11y';
import hooks from 'eslint-plugin-react-hooks';
import { defineConfig, globalIgnores } from 'eslint/config';
import tseslint from 'typescript-eslint';
import { exactMoney } from './tools/lint/exact-money.ts';

const limits = {
  complexity: ['error', 10],
  'max-depth': ['error', 3],
  'max-params': ['error', 4],
  'max-lines-per-function': ['error', { max: 60, skipBlankLines: true, skipComments: true }],
};

const sameEachTime = {
  'no-restricted-syntax': [
    'error',
    {
      selector: 'NewExpression[callee.name="Date"][arguments.length=0]',
      message: 'Pass the time in.',
    },
    {
      selector: 'MemberExpression[object.name="Date"][property.name="now"]',
      message: 'Pass the time in.',
    },
    {
      selector: 'MemberExpression[object.name="Math"][property.name="random"]',
      message: 'Pass it in.',
    },
  ],
  'no-restricted-globals': ['error', 'fetch', 'localStorage'],
};

export default defineConfig(
  globalIgnores([
    'target',
    'web/dist',
    'packages/*/dist',
    'crates/*/build',
    'tests/worker/build',
    '**/.wrangler',
    '**/generated.ts',
  ]),
  comments.recommended,
  {
    files: ['**/*.ts', '**/*.tsx'],
    extends: [tseslint.configs.strictTypeChecked, tseslint.configs.stylisticTypeChecked],
    languageOptions: { parserOptions: { projectService: true } },
    rules: {
      ...limits,
      ...sameEachTime,
      '@typescript-eslint/no-explicit-any': 'error',
      '@typescript-eslint/consistent-type-assertions': ['error', { assertionStyle: 'never' }],
      '@typescript-eslint/switch-exhaustiveness-check': 'error',
      '@typescript-eslint/ban-ts-comment': 'error',
      '@typescript-eslint/restrict-template-expressions': ['error', { allowNumber: true }],
      '@eslint-community/eslint-comments/require-description': 'error',
      '@eslint-community/eslint-comments/no-unlimited-disable': 'error',
    },
  },
  {
    // Only these define what an amount is, and how it is written, with plain numbers.
    files: ['web/src/**/*.ts', 'web/src/**/*.tsx', 'packages/**/*.ts'],
    ignores: ['**/cents.ts', 'web/src/domain/money.ts'],
    plugins: { openmind: { rules: { 'exact-money': exactMoney } } },
    rules: { 'openmind/exact-money': 'error' },
  },
  {
    files: ['**/*.tsx'],
    extends: [a11y.flatConfigs.strict, hooks.configs.flat.recommended],
    rules: {
      // Safari forgets that a list is one when it shows no bullets.
      'jsx-a11y/no-redundant-roles': ['error', { ul: ['list'] }],
      'max-lines-per-function': ['error', { max: 120, skipBlankLines: true, skipComments: true }],
    },
  },
  {
    // A suite is one long function of short tests.
    files: ['**/*.test.ts', '**/*.test.tsx'],
    rules: { 'max-lines-per-function': 'off' },
  },
);
