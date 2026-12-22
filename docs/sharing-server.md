# A sharing server for links

Sharing by file needs nothing. Sharing by **link** needs one small folder on a web host you control.
It takes about ten minutes, once.

## What you need

A web host that runs **PHP 8** and serves pages over **https** (ordinary shared hosting is enough).
Plain http only works for testing on your own computer, because browsers will not encrypt without it.

## Set it up

1. Build the folder (from `app/`):

   ```bash
   scripts/build-share-server.sh ~/portmanteau-share --release
   ```

2. Open `~/portmanteau-share/relay-config.php` and put a long key of your own between the quotes.
3. Upload the whole folder to your web host, for example as `https://example.com/share/`.
4. In Portmanteau, **File › Share with someone… › As a link**, and enter that address and the key.

The reader needs neither: they just click the link.

## Settings (`relay-config.php`)

| Setting | Meaning | Default |
| --- | --- | --- |
| `key` | Needed to make a new link. Empty means nobody can. | empty |
| `data_dir` | Where the encrypted files are kept. A folder outside the web root is best. | `relay-data` beside the script |
| `max_file` | Largest single copy, in bytes | 25 MB |
| `max_total` | Space all of them may take | 500 MB |

PHP limits uploads to 8 MB by default. A larger book (mostly pictures) needs `post_max_size` raised,
for example to `30M`, in the host's PHP settings.

On Apache the script writes a `.htaccess` that blocks the data folder (needs `AllowOverride` to allow
it). On nginx, block `/relay-data/` in the site's configuration or move `data_dir` elsewhere.

## What the server can and cannot see

- Every copy and reply is encrypted in the browser or app before it is sent (AES-GCM, 256 bit). The key is
  in the part of the link after `#`, which is never sent to any server.
- The server does see file sizes, times and IP addresses, like any web server.
- "Working on" notes (a name, a chapter id and a time) are encrypted the same way. An editing link sends one
  when you change chapter and every few minutes while the window is in front.
- You are also the one serving the web app your readers run. Someone who took over the host could change
  that app and read what readers open. Keep the host as safe as anything else that holds your work.
- Anyone who has a link can read that copy and send a reply to it. Links expire (7, 30 or 90 days), and
  **File › Shared links… › Stop sharing** ends one at once.
- Links, their keys and the server's key are remembered on the device that made them, not in the project.
  On another computer the reply cannot be fetched.

## Updating

Build the folder again into a new place and upload it over the old one, **except `relay-config.php`**:
the new one is blank and would replace your key. Stored links are not affected.
