PREFIX ?= /usr/local
BIN := target/release/vpx

.PHONY: all install uninstall test clean
all: $(BIN)

$(BIN): Cargo.toml $(wildcard src/*.rs src/ui/*.rs)
	cargo build --release

install: $(BIN)
	install -Dm755 $(BIN) $(DESTDIR)$(PREFIX)/bin/vpx
	install -Dm644 shell/bash.sh $(DESTDIR)/usr/share/bash-completion/completions/vpx
	install -Dm644 shell/nushell.nu $(DESTDIR)$(PREFIX)/share/vpx/vpx.nu

uninstall:
	rm -f $(DESTDIR)$(PREFIX)/bin/vpx $(DESTDIR)/usr/share/bash-completion/completions/vpx
	rm -rf $(DESTDIR)$(PREFIX)/share/vpx

test:
	cargo test

clean:
	cargo clean
