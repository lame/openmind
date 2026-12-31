import { useEffect, useRef, useState } from 'react';
import type { Api } from '../api/client.ts';
import type { Platform } from '../platform/platform.ts';
import { drawIn } from './elements.tsx';
import type { PageLink } from './link.ts';
import style from './live.module.css';
import { openRoom, type Parts } from './room.ts';
import { Screens } from './screens.tsx';
import { Visit } from './visit.ts';
import { type Spoken, SpokenProvider } from './words.ts';

export interface LiveFacts {
  readonly api: Api;
  readonly page: PageLink | null;
  readonly platform: Platform;
  readonly spoken: Spoken;
  readonly kit: Omit<Parts, 'draw'>;
  readonly forgetStop: () => void;
}

/** The page where a webinar or a meeting takes place, and what comes before and after it. */
export function LiveApp({ api, page, platform, spoken, kit, forgetStop }: LiveFacts) {
  const place = useRef<HTMLDivElement>(null);
  const [visit, setVisit] = useState<Visit>();
  useEffect(() => {
    const made = new Visit({
      api,
      page,
      platform,
      forgetStop,
      openRoom: async (ask) => {
        if (place.current === null) {
          throw new Error('The page has no place for the room');
        }
        await openRoom(
          { ...ask, texts: spoken.texts, place: place.current, platform },
          { ...kit, draw: drawIn },
        );
      },
    });
    setVisit(made);
    return () => {
      made.end();
    };
  }, [api, page, platform, spoken, kit, forgetStop]);
  return (
    <SpokenProvider value={spoken}>
      {visit !== undefined && <Screens visit={visit} />}
      {/* The meeting kit fills it, and React leaves it alone. */}
      <div ref={place} className={style['room']} />
    </SpokenProvider>
  );
}
