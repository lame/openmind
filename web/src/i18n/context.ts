import { createContext, useContext } from 'react';
import { type AppLanguage, type Messages, messagesIn } from './messages.ts';

const Language = createContext<AppLanguage>('en');

export const LanguageProvider = Language.Provider;
export const useLanguage = (): AppLanguage => useContext(Language);
export const useMessages = (): Messages => messagesIn(useLanguage());
