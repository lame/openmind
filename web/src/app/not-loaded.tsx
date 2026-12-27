import { Alert, Button, Page } from '../ui/page.tsx';

/** Shown when the texts did not come, so it says what it says in each language. */
export function NotLoaded({ onAgain }: { onAgain: () => void }) {
  return (
    <Page>
      <Alert>The page did not load. Please try again.</Alert>
      <p lang="es">La página no se cargó. Inténtalo de nuevo.</p>
      <Button onPress={onAgain}>Try again · Intentar de nuevo</Button>
    </Page>
  );
}
