import { useState } from 'react';
import { useMessages } from '../../i18n/context.ts';
import { usePlatform } from '../../platform/platform.ts';
import { Button, Row } from '../../ui/page.tsx';

/** Puts a text where another app can paste it, and says whether that worked. */
export function CopyButton({ text, label, said }: { text: string; label: string; said?: string }) {
  const texts = useMessages().marketingPage;
  const { copy } = usePlatform();
  const [worked, setWorked] = useState<boolean>();
  return (
    <Row>
      <Button quiet said={said} onPress={() => void copy(text).then(setWorked)}>
        {label}
      </Button>
      {worked !== undefined && <span role="status">{worked ? texts.copied : texts.notCopied}</span>}
    </Row>
  );
}
