/** Where a page keeps short texts. `sessionStorage` is one. */
export interface Keep {
  getItem(name: string): string | null;
  setItem(name: string, text: string): void;
  removeItem(name: string): void;
}

/** A browser can forbid a page to keep anything. Then it lasts until the page is left. */
export function careful(find: () => Keep): Keep {
  const inPage = new Map<string, string>();
  const attempt = <T>(act: (keep: Keep) => T, otherwise: () => T): T => {
    try {
      return act(find());
    } catch {
      return otherwise();
    }
  };
  return {
    getItem: (name) =>
      inPage.get(name) ??
      attempt(
        (keep) => keep.getItem(name),
        () => null,
      ),
    setItem: (name, text) => {
      attempt(
        (keep) => {
          keep.setItem(name, text);
          inPage.delete(name);
        },
        () => {
          inPage.set(name, text);
        },
      );
    },
    removeItem: (name) => {
      inPage.delete(name);
      attempt(
        (keep) => {
          keep.removeItem(name);
        },
        () => undefined,
      );
    },
  };
}
