# CinnaClip — development tasks. `make help` lists the targets.
BIN_DEBUG   := target/debug/cinnaclip
BIN_RELEASE := target/release/cinnaclip
DEB_DIR     := target/deb

.PHONY: help setup build release dist check fmt test e2e focus paste capture screens themes soak memlog dev open-clip open-emoji open-chars install deb deb-test emoji-data clean

help:
	@echo "make setup        apt dependencies + clippy/rustfmt (once; asks for sudo)"
	@echo "make check        fmt --check + clippy -D warnings + cargo test   <- mandatory"
	@echo "make e2e          real test in Xvfb (your session and history are not touched), also at 2× scale"
	@echo "make focus        task 1.1: 20 openings per open app in your real session (dev instance, no typing)"
	@echo "make paste        task 1.2: pasting into the real apps installed (isolated Xvfb, temporary profiles, no network)"
	@echo "make capture      task 1.3: capture from real apps (screenshots, Firefox, Nemo, OnlyOffice) in Xvfb"
	@echo "make screens      task 1.4: in your real session, opens CinnaClip on each monitor and corner (dev instance, no clicks)"
	@echo "make themes       task 1.5: WCAG contrast and screenshots with the installed Mint themes (Xvfb)"
	@echo "make soak         task 1.6: accelerated heavy use in Xvfb (stable own RAM, no orphan PNGs)"
	@echo "make memlog       task 1.6: records the RAM of your installed CinnaClip every 5 min (summary: scripts/mem-log.sh --report)"
	@echo "make dev          DEV instance in the foreground with logs (io.github.abelrgr.CinnaClip.Devel)"
	@echo "make open-clip    (another terminal) opens the dev instance's window; also open-emoji / open-chars"
	@echo "make install      installs the release version for your user (changes shortcuts and autostart)"
	@echo "make deb          .deb package (needs cargo-deb)"
	@echo "make deb-test     installs and updates the .deb in a clean Ubuntu 24.04 (needs docker)"
	@echo "make emoji-data   regenerates data/emoji.tsv from emojibase (needs npm)"

setup:
	scripts/dev-setup.sh

build:
	cargo build

release:
	cargo build --release

fmt:
	cargo fmt

check:
	cargo fmt --check
	cargo clippy --all-targets -- -D warnings
	cargo test

e2e: release
	scripts/e2e.sh $(BIN_RELEASE)
	scripts/hidpi-test.sh $(BIN_RELEASE)
	scripts/return-test.sh $(BIN_RELEASE)
	scripts/desktops-test.sh $(BIN_RELEASE)

focus: build
	scripts/focus-test.sh 20

paste: release
	scripts/paste-test.sh $(BIN_RELEASE)

capture: release
	scripts/capture-test.sh $(BIN_RELEASE)

screens: build
	scripts/screens-test.sh

themes: release
	scripts/themes-test.sh $(BIN_RELEASE)

soak: release
	scripts/soak-test.sh 30 $(BIN_RELEASE)

memlog:
	scripts/mem-log.sh 5

dev: build
	$(BIN_DEBUG)

open-clip:
	$(BIN_DEBUG) --clipboard

open-emoji:
	$(BIN_DEBUG) --emoji

open-chars:
	$(BIN_DEBUG) --chars

install:
	./install.sh

# The templates in packaging/ contain @BIN@; here it is replaced with the package's path.
dist:
	cargo build --profile dist

deb: dist
	@command -v cargo-deb >/dev/null || { echo "Missing cargo-deb: cargo install cargo-deb"; exit 2; }
	mkdir -p $(DEB_DIR)
	sed 's|@BIN@|/usr/bin/cinnaclip|g' packaging/io.github.abelrgr.CinnaClip.desktop.in > $(DEB_DIR)/io.github.abelrgr.CinnaClip.desktop
	sed 's|@BIN@|/usr/bin/cinnaclip|g' packaging/cinnaclip-autostart.desktop.in > $(DEB_DIR)/cinnaclip-autostart.desktop
	scripts/third-party.py > $(DEB_DIR)/THIRD-PARTY-LICENSES
	cargo deb --no-build

deb-test: deb
	scripts/deb-test.sh
	scripts/apt-repo-test.sh

emoji-data:
	scripts/update-emoji-data.sh

clean:
	cargo clean
