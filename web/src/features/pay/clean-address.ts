import { useRouter } from '@tanstack/react-router';
import { useEffect } from 'react';

/** What a bank adds to the address when it sends the person back. One of them opens the payment. */
const FROM_THE_BANK = ['redirect_status', 'payment_intent', 'setup_intent'];

/** Takes it out of the address, so that it stays in no list of visited pages. */
export function useCleanAddress(): void {
  const { history } = useRouter();
  useEffect(() => {
    const { pathname, search } = history.location;
    const names = [...new URLSearchParams(search).keys()];
    if (names.some((name) => FROM_THE_BANK.includes(name))) {
      history.replace(pathname);
    }
  }, [history]);
}
