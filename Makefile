# ==============================================================================
# Makefile for Ajazz AK820 Max Suite (ak820-gui, ak820ctl, ak820d)
# ==============================================================================

PREFIX ?= /usr/local
CARGO ?= $(shell command -v cargo 2>/dev/null || echo "nix develop --command cargo")
CARGO_TARGET_DIR ?= target
BINDIR = $(DESTDIR)$(PREFIX)/bin
SHARE = $(DESTDIR)$(PREFIX)/share
UDEVDIR = $(DESTDIR)$(if $(filter /usr,$(PREFIX)),/usr/lib/udev/rules.d,/etc/udev/rules.d)
UNITDIR = $(DESTDIR)$(if $(filter /usr,$(PREFIX)),/usr/lib/systemd/user,/etc/systemd/user)
ARCHDIR = $(abspath $(CARGO_TARGET_DIR))/arch
DISTDIR = $(abspath $(CARGO_TARGET_DIR))/dist
VERSION ?= $(shell cargo pkgid --locked -p ajazz-cli 2>/dev/null | sed 's/.*@//' || echo "3.0.0")
UNIV_NAME = ajazz-ak820-max-$(VERSION)-linux-universal

.PHONY: all build test check gui cli daemon install install-pkg update uninstall clean arch arch-package package-arch package-universal

all: build

build:
	$(CARGO) build --release --locked --workspace

test:
	$(CARGO) test --workspace --locked

check:
	$(CARGO) fmt --all --check
	$(CARGO) clippy --workspace --locked --all-targets -- -D warnings
	$(CARGO) test --workspace --locked

gui:
	$(CARGO) run --bin ak820-gui

cli:
	$(CARGO) run --bin ak820ctl -- status

daemon:
	$(CARGO) run --bin ak820d

install:
	@sudo PREFIX=$(PREFIX) ./scripts/install.sh install

install-pkg:
	install -d "$(BINDIR)" "$(UDEVDIR)" "$(UNITDIR)" "$(SHARE)/applications" \
		"$(SHARE)/icons/hicolor/scalable/apps" "$(SHARE)/licenses/ajazz-ak820-max"
	for bin in ak820-gui ak820ctl ak820d; do \
		install -m755 "$(CARGO_TARGET_DIR)/release/$$bin" "$(BINDIR)/$$bin" || exit 1; \
	done
	install -m644 nix/70-ajazz-ak820.rules "$(UDEVDIR)/70-ajazz-ak820.rules"
	install -m644 nix/ak820d.service "$(UNITDIR)/ak820d.service"
	install -m644 assets/ajazz-ak820-max.desktop "$(SHARE)/applications/ajazz-ak820-max.desktop"
	install -m644 assets/icons/ajazz-ak820-max.svg "$(SHARE)/icons/hicolor/scalable/apps/ajazz-ak820-max.svg"
	for size in 48x48 64x64 128x128 256x256 512x512; do \
		install -Dm644 "assets/icons/hicolor/$$size/apps/ajazz-ak820-max.png" \
			"$(SHARE)/icons/hicolor/$$size/apps/ajazz-ak820-max.png"; \
	done
	install -m644 LICENSE-MIT "$(SHARE)/licenses/ajazz-ak820-max/LICENSE-MIT"
	install -m644 LICENSE-APACHE "$(SHARE)/licenses/ajazz-ak820-max/LICENSE-APACHE"

update:
	@sudo PREFIX=$(PREFIX) ./scripts/install.sh update

uninstall:
	@sudo PREFIX=$(PREFIX) ./scripts/install.sh uninstall

clean:
	$(CARGO) clean

arch: build
	$(MAKE) arch-package

arch-package:
	test -n "$(VERSION)"
	install -d "$(ARCHDIR)"
	sed 's/@VERSION@/$(VERSION)/g' packaging/arch/PKGBUILD.in > "$(ARCHDIR)/PKGBUILD"
	cd "$(ARCHDIR)" && AJAZZ_ROOT="$(CURDIR)" AJAZZ_TARGET="$(abspath $(CARGO_TARGET_DIR))" makepkg --clean --force

package-arch:
	cd packaging/arch && makepkg -si

package-universal: build
	rm -rf "$(DISTDIR)/$(UNIV_NAME)"
	install -d "$(DISTDIR)/$(UNIV_NAME)/bin" "$(DISTDIR)/$(UNIV_NAME)/scripts" \
		"$(DISTDIR)/$(UNIV_NAME)/nix" "$(DISTDIR)/$(UNIV_NAME)/assets/icons"
	for bin in ak820-gui ak820ctl ak820d; do \
		install -m755 "$(CARGO_TARGET_DIR)/release/$$bin" "$(DISTDIR)/$(UNIV_NAME)/bin/$$bin" || exit 1; \
	done
	install -m755 scripts/install.sh "$(DISTDIR)/$(UNIV_NAME)/scripts/install.sh"
	cp -r nix/* "$(DISTDIR)/$(UNIV_NAME)/nix/"
	install -m644 assets/ajazz-ak820-max.desktop "$(DISTDIR)/$(UNIV_NAME)/assets/ajazz-ak820-max.desktop"
	cp -r assets/icons "$(DISTDIR)/$(UNIV_NAME)/assets/"
	install -m644 README.md LICENSE-MIT LICENSE-APACHE "$(DISTDIR)/$(UNIV_NAME)/"
	tar -C "$(DISTDIR)" -czf "$(DISTDIR)/$(UNIV_NAME).tar.gz" "$(UNIV_NAME)"
	rm -rf "$(DISTDIR)/$(UNIV_NAME)"
