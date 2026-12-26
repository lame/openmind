import { useState } from 'react';
import { useMessages } from '../../i18n/context.ts';
import { SelectField } from '../../parts/form.tsx';
import { useCodeText, useWorkingCodes } from './codes.tsx';
import { CopyButton } from '../../parts/copy-button.tsx';

/** Finds a code that works now, to copy into what someone is writing. */
export function CodeToTell() {
  const texts = useMessages().codesPage;
  const codeText = useCodeText();
  const codes = useWorkingCodes();
  const [picked, setPicked] = useState('');
  const code = codes.find(({ discount_id }) => discount_id === picked);
  if (codes.length === 0) {
    return null;
  }
  return (
    <>
      <SelectField
        name="code_to_tell"
        label={texts.tell}
        value={picked}
        choices={[
          ['', texts.noCode],
          ...codes.map((one) => [one.discount_id, codeText(one)] as const),
        ]}
        onPick={setPicked}
      />
      {code !== undefined && (
        // Another code is another button, or it would still say that the last one was copied.
        <CopyButton
          key={code.discount_id}
          text={code.code}
          label={texts.copy}
          said={texts.copyThis(code.code)}
        />
      )}
    </>
  );
}
