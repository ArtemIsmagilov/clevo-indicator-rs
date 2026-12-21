DSTDIR ?= /usr/local
BINDIR := $(DSTDIR)/bin
TARGET := target/release/clevo-indicator-rs
INSTALLED := $(BINDIR)/clevo-indicator-rs

# Restrict execution to the invoking desktop user's primary group.
# Ubuntu's desktop user is usually in `adm`, but Fedora's is not.
INSTALL_GROUP ?= $(shell id -gn "$${SUDO_USER:-$${USER:-root}}" 2>/dev/null || echo root)

.PHONY: all install test uninstall clean

all:
	cargo build --release

install: all
	@echo "Install to $(INSTALLED)"
	@sudo install -d -m 755 $(BINDIR)
	@sudo install -m 4750 -g '$(INSTALL_GROUP)' $(TARGET) $(INSTALLED)

test:
	cargo test

uninstall:
	@echo "Remove $(INSTALLED)"
	@sudo rm -f $(INSTALLED)

clean:
	cargo clean
