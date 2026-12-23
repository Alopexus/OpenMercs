# ADR 0338: The launcher shows a message from the team

- Status: **Accepted**, 2026-12-24, on the owner's word, after he had seen its
  pictures. Desktop launcher only. Android has none yet.
- Related: [ADR 0157](0157-the-game-on-the-master-server.md) (the HTTP client it
  uses), [ADR 0195](0195-a-log-and-a-crash-report-a-tester-can-send.md).

## Context

The owner, the day before the public launch: "it might be nice to add an MOTD to the
Launcher as well that perhaps sources what it presents from a dedicated
motd.openmercs.com subdomain". A known fault or a server down for an hour could be
told until now only through the website or a release.

## Decision

1. **One file**, `https://motd.openmercs.com/v1.json`, in a public bucket with no
   code behind it (`tools/motd/README.md`). It is read when the launcher opens, once.
2. **It waits for nothing and nothing waits for it.** It is fetched on a thread of its
   own, at most 8 seconds and 16 KB. No network, another status, a redirect or a
   file that does not read is no message, and nothing is said of it. It is asked for by
   an installed launcher after its health check, as the look for updates is, so a
   build folder asks for nothing unless `MERCS_MOTD_URL` names a place.
3. **Text and one link.** No pictures and no markup; control characters and marks
   that turn the direction of writing are dropped. The link leads to the project's
   site or its GitHub page and to nowhere else, checked when the file is read and
   again when it is pressed. The file is not signed: signing would put the update
   key's care in the way of a message written in a hurry, and with this the worst
   that a stranger who held the address could do is put words on the page.
4. **The first message that applies**, by its dates and versions, is shown, so that
   players on an old version can be told to update and the others the news. × puts
   it away for good, by its `id`, and does not bring up the one below it.
5. **Nothing of the player is sent**: the request is a plain `GET` with
   `OpenMercs/` and the network crate's version in `User-Agent`, as the master
   server's are. The host sees an internet address, as any website does. **UPDATES** has a switch that stops it.
6. **The player's choice is `launcher-messages.json`**, not a field of
   `launcher.json`: that file refuses a field it does not know, and a launcher rolled
   back to 1.0.1 could then read no settings at all.
7. `mercs-launcher --snapshot home.png v1.json` draws a file before it is
   published, and names what is wrong with it.

## Consequences

- A launcher from before this shows no message, so the first can reach only players
  who have updated.
- Every opening is one read of the bucket. JSON is not cached at Cloudflare's edge by
  default, so a new file is seen at once.
