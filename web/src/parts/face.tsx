import { type ReactNode, useState } from 'react';
import { initials } from '../domain/names.ts';
import style from './face.module.css';

export interface Named {
  readonly given_name: string;
  readonly family_name: string;
}

/**
 * The photo of someone, or else the first letters of their name. It says nothing aloud, because their
 * name always stands beside it.
 */
export function Face({
  name,
  photo,
  size = 'row',
}: {
  name: Named;
  /** Where it is, as the server says it. */
  photo?: string | null | undefined;
  size?: 'row' | 'large';
}) {
  const [failed, setFailed] = useState<string>();
  return (
    <span className={style[size]} aria-hidden="true">
      {photo == null || photo === failed ? (
        initials(name)
      ) : (
        <img
          className={style['face']}
          src={photo}
          alt=""
          loading="lazy"
          onError={() => {
            setFailed(photo);
          }}
        />
      )}
    </span>
  );
}

/** What a list says about someone, with their face before it. */
export function WithFace({
  children,
  ...who
}: {
  name: Named;
  photo?: string | null | undefined;
  size?: 'row' | 'large';
  children: ReactNode;
}) {
  return (
    <div className={style['beside']}>
      <Face {...who} />
      <div>{children}</div>
    </div>
  );
}
