import { Component, type ReactNode } from 'react';
import { Alert, Button, Page } from './page.tsx';

/** Shown when a part of the program did not come. It may be the texts, so it says this in each language. */
export function NotLoaded({ onAgain }: { onAgain: () => void }) {
  return (
    <Page>
      <Alert>The page did not load. Please try again.</Alert>
      <p lang="es">La página no se cargó. Inténtalo de nuevo.</p>
      <Button onPress={onAgain}>Try again · Intentar de nuevo</Button>
    </Page>
  );
}

interface GuardFacts {
  /** What stands there in place of what could not be drawn. `again` draws it once more. */
  readonly instead: (again: () => void) => ReactNode;
  readonly children: ReactNode;
}

/** Keeps a fault in one part of the screen from taking the rest with it. */
export class Guard extends Component<GuardFacts, { readonly failed: boolean }> {
  static getDerivedStateFromError() {
    return { failed: true };
  }

  override state = { failed: false };

  readonly #again = () => {
    this.setState({ failed: false });
  };

  override render() {
    const { instead, children } = this.props;
    return this.state.failed ? instead(this.#again) : children;
  }
}
