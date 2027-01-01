# vpx

Small, friendly front-end for XBPS. Two dependencies (`ratatui`, `nucleo-matcher`), follows your terminal colors.

```sh
make && sudo make install
```

```
vpx                  browser (TUI)
vpx <pkg>            details (or search if no exact match)
vpx -s <word>        search
vpx -i|-r <pkg>...   install / remove (also: add, rm)
vpx -u               upgrade (also: up)
vpx help             commands (vpx help more for all)
```

TUI: type to fuzzy search · `enter` install · `tab` Installed/All/Updates/Clean · `esc` then `space` mark, `x` remove, `U` upgrade, `d`/`u` scroll, `q` quit

Installs run inside the right panel: type the sudo password and answer xbps there
(needs `script` from util-linux). The Clean tab clears the package cache,
orphans and old kernels.

Nushell: add `use /usr/local/share/vpx/vpx.nu *` to `config.nu`.

Optional: `sudo`/`doas`, `xmirror` (`vpx mirror`), `xtools` (`vpx src sum`).

## Keys shared by vpx, gx, tx and sxu

| key | does |
| --- | --- |
| `j` `k` / arrows | move |
| `tab`, `1` `2` `3` | change view |
| `/` | search |
| `enter` | main action |
| `r` | refresh |
| `?` | all keys |
| `esc` | back / clear |
| `q` | quit |
