import { createContext, useContext } from 'react';

/** What our parts say by themselves. They know no language, so whoever shows them passes it in. */
export interface Words {
  /** Under a form that marks the fields which may not stay empty. */
  readonly needed: string;
  /** Before a dialog closes over something that was typed. */
  readonly typed: string;
  readonly keepOn: string;
  readonly closeAnyway: string;
}

const Said = createContext<Words>({ needed: '', typed: '', keepOn: '', closeAnyway: '' });

export const WordsProvider = Said.Provider;
export const useWords = (): Words => useContext(Said);
