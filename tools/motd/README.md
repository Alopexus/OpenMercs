# The launcher's message

What the launcher shows under PLAY on Home (ADR 0338). It is one file,
`v1.json`, at `https://motd.openmercs.com/v1.json`. The launcher reads it once each
time it opens. To change what players see, replace the file. No release is needed.

`v1.json` here is a draft to start from, not what is published.

## Writing one

| Field | |
| --- | --- |
| `id` | Any short name. A player who pressed × does not see that `id` again, so **give a new message a new `id`**. Keep the old one to correct a typing error. |
| `title` | One line, at most 80 characters |
| `text` | Optional. At most 600 characters and 6 lines; `\n` begins a line. Plain text only |
| `important` | Optional. `true` shows it in amber |
| `link` | Optional: a `label` and a `url`. The address may be only `https://openmercs.com`, `https://www.openmercs.com` or `https://github.com/Alopexus/OpenMercs` and pages under them, in letters, digits and `/ . _ ~ -`. For a video or another site, link a page of your own that leads there |
| `from`, `until` | Optional: `2026-12-25` (midnight UTC) or `2026-12-25T18:30:00Z` |
| `versions` | Optional: whom it is for, as `<1.0.2` or `>=1.0.0, <1.1.0` |

The launcher shows **the first message in the list that is for this player now**, and
only that one. So put a message for old versions above the news for everyone:

```json
{
  "schema": 1,
  "messages": [
    { "id": "update-102", "important": true, "versions": "<1.0.2",
      "title": "Please update to 1.0.2",
      "text": "It fixes a crash at the end of a mission. Open UPDATES on the left." },
    { "id": "news-3", "title": "Co-op night on Saturday" }
  ]
}
```

For no message, publish `{ "schema": 1, "messages": [] }`.

## Looking before publishing

A mistake in the file reaches players as no message at all, so look first. This draws
Home as a player of this version would see it, or says what is wrong:

```text
mercs-launcher --snapshot home.png v1.json
mercs-launcher --snapshot home960.png v1.json
```

The second is the smallest window. A message whose `from` is still to come is
not drawn: take the date out while you look.

To try it in a running launcher, set `MERCS_MOTD_URL` to an `https://` address, or
to one on this computer such as `http://127.0.0.1:8787/v1.json`.

## Publishing

Once, in the Cloudflare dashboard, on the account that holds `openmercs.com`:

1. **R2**: create a bucket named `openmercs-motd`. Keep it apart from
   `openmercs-reports`, which holds players' reports and must stay private.
2. Upload `v1.json` to it.
3. In the bucket's settings, under **Custom Domains**, connect
   `motd.openmercs.com`. Leave the public development address (`r2.dev`) off.

Open `https://motd.openmercs.com/v1.json` in a browser: it should show the text.

From then on, upload a new `v1.json` over the old one. Cloudflare does not keep a
copy of a `.json` file by default, so the next launcher to open has the new one.

No API token is needed for any of this. A token that may create buckets may also
write to the one with the reports.
