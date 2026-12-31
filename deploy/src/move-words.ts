/** One plain sentence for every fault word that the move can report. */
const SENTENCES: Readonly<Record<string, string>> = {
  called_off: 'A person called off the move before it was finished.',
  needs_newer_release:
    'The old instance has seen more migrations than this release knows. Put a newer release here first.',
  wrong_root_key:
    'The old instance has a different root key. Only the one that made the ticket can open its copies.',
  not_taken: 'The old instance no longer has a ticket that this instance took.',
  manifest_not_readable:
    'The manifest of the backup does not open with the root key of this instance.',
  too_large: 'The backup is larger than this release can hold.',
  tables_differ:
    'The backup was restored in an empty database, and its tables did not come back the same.',
  files_differ:
    'A file that was copied here has another size or checksum than the one left behind.',
  out_of_time: 'There was no time left before the old instance goes on by itself.',
  stop_ended: 'The stop of the old instance has already ended.',
  too_late: 'The hour after the old instance stopped is over.',
  not_stopped: 'The old instance has not finished stopping.',
  not_there: 'The old instance does not know this move any more.',
  taken: 'The old instance is held by another stop.',
  let_go_owed:
    'The old instance has not heard yet that the move was called off. It tries again by itself. Run the command again in some minutes, at the latest after the hour that a stop lasts.',
  over: 'The ticket or its claim is over.',
  wrong_place: 'The old instance has another address or another stop number.',
  backup_too_old: 'The backup began before the old instance stopped.',
  backup_not_checked: 'The backup is not finished and checked yet.',
  moved: 'The old instance has already given over to another stop.',
  refused: 'The old instance refused the request.',
};

/** The sentence for a fault word, or null when this installer does not know it. */
export function moveSentence(word: string): string | null {
  return SENTENCES[word] ?? null;
}
