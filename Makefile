CARGO ?= cargo
PREFIX ?= /usr/local
DESTDIR ?=
BIN ?= oha

.PHONY: all clean install uninstall test fmt

all:
	$(CARGO) build --release

test:
	$(CARGO) test

fmt:
	$(CARGO) fmt

clean:
	$(CARGO) clean

install:
	$(CARGO) build --release
	install -d $(DESTDIR)$(PREFIX)/bin
	install -m 0755 target/release/$(BIN) $(DESTDIR)$(PREFIX)/bin/$(BIN)

uninstall:
	rm -f $(DESTDIR)$(PREFIX)/bin/$(BIN)
