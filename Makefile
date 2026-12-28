PREFIX ?= /usr/local
BINDIR ?= $(PREFIX)/bin
DATADIR ?= $(PREFIX)/share
BASH_DIR := $(DATADIR)/bash-completion/completions
ZSH_DIR := $(DATADIR)/zsh/site-functions
FISH_DIR := $(DATADIR)/fish/vendor_completions.d
BIN := target/release/yester

.PHONY: build install uninstall test

build:
	cargo build --release --locked

test:
	cargo test --locked

# Run `make` first as your user, then `sudo make install`, so cargo never runs as root.
install:
	@test -x $(BIN) || { echo "Run 'make' first (without sudo)."; exit 1; }
	mkdir -p $(DESTDIR)$(BINDIR) $(DESTDIR)$(BASH_DIR) $(DESTDIR)$(ZSH_DIR) $(DESTDIR)$(FISH_DIR)
	install -m 755 $(BIN) $(DESTDIR)$(BINDIR)/yester
	$(BIN) completions bash > $(DESTDIR)$(BASH_DIR)/yester
	$(BIN) completions zsh > $(DESTDIR)$(ZSH_DIR)/_yester
	$(BIN) completions fish > $(DESTDIR)$(FISH_DIR)/yester.fish

uninstall:
	rm -f $(DESTDIR)$(BINDIR)/yester
	rm -f $(DESTDIR)$(BASH_DIR)/yester $(DESTDIR)$(ZSH_DIR)/_yester $(DESTDIR)$(FISH_DIR)/yester.fish
