# vx

Small, friendly front-end for XBPS. Two dependencies (`ratatui`, `nucleo-matcher`), follows your terminal colors.

```sh
make && sudo make install
```

```
vx                  browser (TUI)
vx <pkg>            details (or search if no exact match)
vx -s <word>        search
vx -i|-r <pkg>...   install / remove (also: add, rm)
vx -u               upgrade (also: up)
vx help             commands (vx help more for all)
```

TUI: type to fuzzy search · `enter` install · `tab` Installed/All/Updates/Clean · `esc` then `space` mark, `x` remove, `U` upgrade, `d`/`u` scroll, `q` quit

Installs run inside the right panel: type the sudo password and answer xbps there
(needs `script` from util-linux). The Clean tab clears the package cache,
orphans and old kernels.

Nushell: add `use /usr/local/share/vx/vx.nu *` to `config.nu`.

Optional: `sudo`/`doas`, `xmirror` (`vx mirror`), `xtools` (`vx src sum`).

## Keys shared by vx, gx, tx and sxu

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
