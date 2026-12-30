import type { Known } from '../../elements/decide-flags.ts';
import type { Who } from '../../elements/clause.ts';

/** What the server decides for made-up flags and visitors. `tools/gen/src/cases.json` lists them. */
export interface Cases {
  readonly draw_key: string;
  readonly flags: Known['flags'];
  readonly segments: Known['segments'];
  readonly cases: readonly {
    readonly now: string;
    readonly who: Who;
    /** For each flag in their order: its variation, the place that decided, and `!` where a test counts. */
    readonly gives: string;
  }[];
}
