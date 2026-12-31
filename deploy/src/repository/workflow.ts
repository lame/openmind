/** The workflow of a small public repository: it asks for a pull request when a release is out. */
export const NEW_RELEASE_WORKFLOW = `name: New release
on:
  schedule:
    - cron: "17 3 * * *"
  workflow_dispatch:
permissions:
  contents: write
  pull-requests: write
  issues: write
concurrency:
  group: openmind-new-release
  cancel-in-progress: false
jobs:
  propose:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7
      - uses: actions/setup-node@8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce # v7
        with:
          node-version: "24"
      - run: npx --yes openmind-host@latest propose --folder . --report "$RUNNER_TEMP/proposal.md"
      - name: Open a proposal
        env:
          GH_TOKEN: \${{ github.token }}
        run: |
          set -euo pipefail
          report="$RUNNER_TEMP/proposal.md"
          if [ ! -f "$report" ]; then
            echo "No new release."
            exit 0
          fi
          version="$(node -p 'JSON.parse(require("fs").readFileSync("openmind/manifest.json", "utf8")).version')"
          if ! printf '%s\\n' "$version" | grep -Eq '^[0-9]+\\.[0-9]+\\.[0-9]+$'; then
            echo "openmind/manifest.json has no version: $version"
            exit 1
          fi
          branch="openmind-$version"
          title="$(sed -n '1p' "$report")"
          if [ -n "$(git ls-remote --heads origin "$branch")" ]; then
            if [ -n "$(gh pr list --head "$branch" --state all --json number --jq '.[].number')" ]; then
              echo "A pull request for $branch is there already."
              exit 0
            fi
            if [ -n "$(gh issue list --state all --search "$title in:title" --json number --jq '.[].number')" ]; then
              echo "An issue for $branch is there already."
              exit 0
            fi
            echo "The branch $branch is on origin without a pull request or issue. Opening one."
          else
            git config user.name "github-actions[bot]"
            bot="github-actions[bot]"
            git config user.email "\${bot}@users.noreply.github.com"
            git checkout -b "$branch"
            git add -A
            git commit -m "Propose Openmind $version"
            git push origin "$branch"
          fi
          if ! gh pr create --head "$branch" --title "$title" --body-file "$report"; then
            {
              cat "$report"
              printf '\\n\\nOpen a pull request here: https://github.com/%s/compare/%s\\n' "$GITHUB_REPOSITORY" "$branch"
            } > "$RUNNER_TEMP/issue.md"
            gh issue create --title "$title" --body-file "$RUNNER_TEMP/issue.md"
          fi
`;
