import type { ReactNode } from 'react';
import style from './page.module.css';

export function Page({ title, children }: { title?: string; children: ReactNode }) {
  return (
    <main className={style['page']}>
      {title !== undefined && <h1 className={style['title']}>{title}</h1>}
      {children}
    </main>
  );
}

export function Facts({ facts }: { facts: readonly (readonly [name: string, value: string])[] }) {
  return (
    <dl className={style['facts']}>
      {facts.map(([name, value]) => (
        <div key={name} className={style['fact']}>
          <dt>{name}</dt>
          <dd>{value}</dd>
        </div>
      ))}
    </dl>
  );
}

export function Button({ onPress, children }: { onPress: () => void; children: ReactNode }) {
  return (
    <button type="button" className={style['button']} onClick={onPress}>
      {children}
    </button>
  );
}
