PREFIX ?= /usr/local
BIN := target/release/vx

.PHONY: all install uninstall test clean
all: $(BIN)

$(BIN): Cargo.toml $(wildcard src/*.rs src/ui/*.rs)
	cargo build --release

install: $(BIN)
	install -Dm755 $(BIN) $(DESTDIR)$(PREFIX)/bin/vx
	install -Dm644 shell/bash.sh $(DESTDIR)/usr/share/bash-completion/completions/vx
	install -Dm644 shell/nushell.nu $(DESTDIR)$(PREFIX)/share/vx/vx.nu

uninstall:
	rm -f $(DESTDIR)$(PREFIX)/bin/vx $(DESTDIR)/usr/share/bash-completion/completions/vx
	rm -rf $(DESTDIR)$(PREFIX)/share/vx

test:
	cargo test

clean:
	cargo clean
