import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "../../api/client";
import type { FoundAccount, ImportSource } from "../../api/types";

/** What this computer still has to bring over. */
interface Left {
  addresses: readonly FoundAccount[];
  oldMail: readonly ImportSource[];
}

interface FoundOnPc {
  /** Addresses other mail programs use and this app does not have; null while still looking. */
  addresses: readonly FoundAccount[] | null;
  oldMail: readonly ImportSource[];
  /** Takes an added address off the list and gives what is left. */
  added: (email: string) => Promise<Left>;
}

/** Old mail can lie in very large folders. The user waits this long for it, and no longer. */
const LAST_WAIT_MS = 3000;

/**
 * What this computer has to bring over (decision 40): addresses, and on the first start old mail.
 * The search is an extra: when it fails the form is still there, so its errors are not shown.
 */
export function useFoundOnPc(isPc: boolean, withOldMail: boolean): FoundOnPc {
  const [addresses, setAddresses] = useState<readonly FoundAccount[] | null>(isPc ? null : []);
  const [oldMail, setOldMail] = useState<readonly ImportSource[]>([]);
  // The search and the adding of a mailbox can end in either order: both read and write here.
  const left = useRef<Left>({ addresses: [], oldMail: [] });
  const addedHere = useRef<ReadonlySet<string>>(new Set());
  const search = useRef<Promise<unknown>>(Promise.resolve());

  useEffect(() => {
    if (!isPc) return;
    let isGone = false;
    const show = (found: readonly FoundAccount[]) => {
      if (isGone) return;
      const fresh = found.filter((a) => !addedHere.current.has(a.email.toLowerCase()));
      left.current = { ...left.current, addresses: fresh };
      setAddresses(fresh);
    };
    const showOldMail = (found: readonly ImportSource[]) => {
      if (isGone) return;
      left.current = { ...left.current, oldMail: found };
      setOldMail(found);
    };
    search.current = Promise.all([
      api.findMailAccounts().then(show, () => show([])),
      withOldMail ? api.findImportSources().then(showOldMail, () => undefined) : undefined,
    ]);
    return () => {
      isGone = true;
    };
  }, [isPc, withOldMail]);

  const added = useCallback(async (email: string) => {
    const address = email.trim().toLowerCase();
    addedHere.current = new Set([...addedHere.current, address]);
    await Promise.race([search.current, new Promise((done) => setTimeout(done, LAST_WAIT_MS))]);
    const addresses = left.current.addresses.filter((a) => a.email.toLowerCase() !== address);
    left.current = { ...left.current, addresses };
    setAddresses((now) => (now === null ? null : addresses));
    return left.current;
  }, []);

  return { addresses, oldMail, added };
}
