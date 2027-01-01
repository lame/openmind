// The borders of docs/design/07-frontend.md, "Layout".
const only = (folder, allowed) => ({
  name: `${folder}-uses-only-what-it-may`,
  severity: 'error',
  from: { path: `^web/src/${folder}/` },
  to: { path: '^web/src/', pathNot: `^web/src/(${[folder, ...allowed].join('|')})/` },
});

/** @type {import('dependency-cruiser').IConfiguration} */
export default {
  forbidden: [
    // Only for the type of an amount.
    only('api', ['domain']),
    only('domain', []),
    only('i18n', ['api', 'domain']),
    only('platform', ['api', 'domain']),
    only('ui', []),
    // It is loaded by other sites, so it must stay small.
    {
      ...only('elements', ['api']),
      from: { path: '^web/src/elements/', pathNot: '\\.test\\.ts$' },
    },
    // A page of its own in a frame. It has none of the screens of the app.
    only('box', ['api', 'domain', 'i18n', 'parts', 'platform', 'testing', 'ui']),
    // The room of a webinar. It loads neither the screens of the app nor their texts.
    {
      ...only('live', []),
      to: {
        path: '^web/src/',
        // Of the parts, it takes the one that says when a mistake is told. That one has no texts.
        pathNot: '^web/src/((live|api|domain|i18n|platform|testing|ui)/|parts/live-check\\.ts$)',
      },
    },
    only('parts', ['api', 'domain', 'i18n', 'platform', 'ui']),
    {
      name: 'the-kit-for-websites-stands-alone',
      severity: 'error',
      from: { path: '^packages/sdk/' },
      to: { path: '^(web|tools|tests)/' },
    },
    {
      name: 'a-feature-uses-no-other-feature',
      severity: 'error',
      from: { path: '^web/src/features/([^/]+)/', pathNot: '\\.test\\.tsx?$' },
      to: { path: '^web/src/(features|app)/', pathNot: '^web/src/features/$1/' },
    },
    {
      // It is one small file for Node, and speaks to an instance only as other programs do.
      name: 'the-command-line-tool-stands-alone',
      severity: 'error',
      from: { path: '^packages/cli/src/' },
      to: {
        path: ['^(web|tools|tests)/', '^packages/(?!cli/)', '^node_modules/'],
        pathNot: '^node_modules/(@types/node|vitest)/',
      },
    },
    { name: 'no-circles', severity: 'error', from: {}, to: { circular: true } },
    { name: 'no-lost-imports', severity: 'error', from: {}, to: { couldNotResolve: true } },
  ],
  options: {
    doNotFollow: { path: 'node_modules' },
    tsPreCompilationDeps: true,
    tsConfig: { fileName: 'web/tsconfig.json' },
  },
};
