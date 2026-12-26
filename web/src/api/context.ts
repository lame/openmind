import { createContext, useContext } from 'react';
import type { Api } from './client.ts';

const Connection = createContext<Api | null>(null);

export const ApiProvider = Connection.Provider;

export function useApi(): Api {
  const api = useContext(Connection);
  if (api === null) {
    throw new Error('useApi outside of ApiProvider');
  }
  return api;
}
