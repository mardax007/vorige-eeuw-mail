import { useCallback, useRef, useState } from "react";
import { api } from "../../api/client";
import type { PairAddress } from "../../api/types";

interface PcPairing {
  /** The PC's mailboxes that are not on this phone yet, once its code was read. */
  addresses: readonly PairAddress[];
  isLinked: boolean;
  /** The mailbox the phone is linked with once it is added; null without a code, or when done. */
  linksWith: string | null;
  /** Takes the text of the PC's code and gives the mailboxes it names. */
  read: (text: string) => Promise<readonly PairAddress[]>;
  /** After a mailbox was added: links the phone when it was the one of the code. True when there
   *  is something to tell: the link, or more mailboxes to add. */
  added: (email: string) => Promise<boolean>;
}

const isSame = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();

/**
 * Setting up a phone from the PC: the code names the mailboxes, the user types their passwords,
 * and the phone is linked as soon as it has the mailbox the contacts travel through.
 * The code holds the pairing key, so it stays in memory and is gone when this page closes.
 */
export function usePcPairing(onError: (e: unknown) => void): PcPairing {
  const [addresses, setAddresses] = useState<readonly PairAddress[]>([]);
  const [isLinked, setIsLinked] = useState(false);
  const [linksWith, setLinksWith] = useState<string | null>(null);
  const left = useRef<readonly PairAddress[]>([]);
  const code = useRef<{ text: string; account: string } | null>(null);

  const read = useCallback(async (text: string) => {
    const offer = await api.readPairCode(text);
    code.current = { text, account: offer.account };
    left.current = offer.addresses;
    setLinksWith(offer.account);
    setAddresses(offer.addresses);
    return offer.addresses;
  }, []);

  const added = useCallback(async (email: string) => {
    left.current = left.current.filter((a) => !isSame(a.email, email));
    setAddresses(left.current);
    const hasMore = left.current.length > 0;
    if (!code.current || !isSame(code.current.account, email)) return hasMore;
    setLinksWith(null);
    try {
      await api.pairWithCode(code.current.text);
    } catch (e: unknown) {
      // The mailbox is in all the same; the phone can be linked later, on its own page.
      onError(e);
      return hasMore;
    }
    code.current = null;
    setIsLinked(true);
    return true;
  }, [onError]);

  return { addresses, isLinked, linksWith, read, added };
}
