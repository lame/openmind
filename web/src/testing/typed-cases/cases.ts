import type { Schemas } from '../../api/client.ts';

type Says = readonly (Schemas['FieldCode'] | null)[];

/** What the server says about made-up texts and numbers. `tools/gen/src/typed_cases.rs` lists them. */
export interface Cases {
  readonly texts: readonly string[];
  readonly kinds: readonly {
    readonly kind: string;
    readonly pattern: string;
    readonly most: number;
    /** The pattern and the server always agree. If not, the server may refuse more. */
    readonly is_whole: boolean;
    /** For each text in their order: 1 where the server can read it. */
    readonly reads: readonly (0 | 1)[];
  }[];
  readonly words: readonly {
    readonly is: 'line' | 'lines';
    readonly least: number;
    readonly most: number;
    readonly says: Says;
  }[];
  /** What is wrong with each text as a new password. */
  readonly passwords: Says;
  readonly numbers: readonly number[];
  readonly wholes: readonly {
    readonly least: number;
    readonly most: number;
    readonly says: Says;
  }[];
}
