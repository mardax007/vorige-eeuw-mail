# Looking on the PC for mail settings (decision 40)

"Postvak toevoegen" looks which e-mail addresses other mail programs on this PC use and offers each
with one button, "Toevoegen". The app finds the settings, the user types only the password (or signs in
with Google). Afterwards the next address and the old mail on the PC are offered. Windows only; a
phone has nothing to look in.

## Where it looks

| Program | Place | What it gives |
| --- | --- | --- |
| Outlook 2007 to 365 | `HKCU\Software\Microsoft\Office\<version>\Outlook\Profiles` (and the older Windows Messaging Subsystem place), account section `9375CFF0413111d3B88A00104B2A6676` | address, name, servers, ports, user names; the PST files of the profile |
| New Outlook | `%LOCALAPPDATA%\Microsoft\Olk\UserSettings.json`, `Identities.IdentityMap` | the address only: its servers are kept in Microsoft's cloud |
| Windows Live Mail, Windows Mail (Vista) | `*.oeaccount` files under the store root from the registry, else `%LOCALAPPDATA%\Microsoft\…` | address, name, servers, ports, user names; the folder with old mail |
| Outlook Express | `HKCU\Software\Microsoft\Internet Account Manager\Accounts` | address, name, servers, ports, user names |

Thunderbird, Eudora and Apple Mail are left out: Martijn excluded them as sources the app looks for
(16 November 2026). The code is `vem-core/src/pcscan/`.

## Rules

- **Reading only.** Registry keys are opened for reading; files are read, never changed.
- **Saved passwords are never read.** Only the value names in `registry::WANTED` and
  `livemail::WANTED` are looked at, and no password is among them. A program that opens other
  programs' passwords is also what a virus scanner stops.
- **Nothing leaves the PC, and nothing is written down.** The log gets the number of addresses, not
  the addresses. The screens get the address, the name and the program, never a server name.
- **Values from another program are checked**: an address must be a whole address, a host a real
  name on the internet (old virus scanners left `127.0.0.1` there), text one line of at most 200
  characters, a file at most 1 MB.
- An address already in the app, also as another address of a mailbox (decision 32), is not offered.

## How the settings are chosen

The servers in an old program are often years old, so our own lookup goes first and the old program is
one step in it (`vem-core/src/lookup.rs`): own table, the domain's autoconfig, ISPDB, **the old program
on this PC**, MX, SRV, a guess. Its hosts are tried for a connection with encryption before they are
used. How that program connected (its encryption setting, POP3) is not copied: the app always uses
IMAP with TLS. A user name that differs from what the lookup says is taken over when the server is of
the same provider.

A host from the old program that is not under the user's own domain counts as **not** looked up: the
user is asked "Klopt dit?" before the password goes there, with a text that says where the name came
from. The server for sending gets the password too, so when it is another one both are named. This is the Network rule in `CLAUDE.md`.

## When the login is refused

A user name taken from an old program can be out of date, so when it is refused the address itself is
tried once, without a question. When that fails too, after `VEM-IMAP-LOGIN-01` or
`VEM-SMTP-LOGIN-01`, the password step also shows "Gebruikersnaam", filled in with what was tried for
the login that was refused (receiving or sending); a change counts for that login only. Before that it
is not shown: most people have no other user name than their address.
