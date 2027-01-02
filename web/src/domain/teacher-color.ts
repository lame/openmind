const TEACHER_COLORS = 8;

const byText = (a: string, b: string): number => {
  if (a < b) {
    return -1;
  }
  return a > b ? 1 : 0;
};

/** The colour of a teacher by their place among all ids, so that the order given does not move it. */
export function teacherColor(id: string, all: readonly string[]): string | undefined {
  const place = [...all].sort(byText).indexOf(id);
  return place === -1 ? undefined : `var(--teacher-${String((place % TEACHER_COLORS) + 1)})`;
}
