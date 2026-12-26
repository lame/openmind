import { createRoot } from 'react-dom/client';
import { pickLanguage } from '../i18n/messages.ts';
import '../ui/tokens.css';
import { App } from './app.tsx';

const place = document.getElementById('app');
if (place === null) {
  throw new Error('index.html has no #app');
}
const language = pickLanguage(navigator.languages);
document.documentElement.lang = language;
createRoot(place).render(<App send={window.fetch.bind(window)} language={language} />);
