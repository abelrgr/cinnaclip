# Canela — tareas de desarrollo. `make help` lista los objetivos.
BIN_DEBUG   := target/debug/canela
BIN_RELEASE := target/release/canela
DEB_DIR     := target/deb

.PHONY: help setup build release dist check fmt test e2e focus paste capture screens themes soak memlog dev open-clip open-emoji open-chars install deb emoji-data clean

help:
	@echo "make setup        dependencias apt + clippy/rustfmt (una vez; pide sudo)"
	@echo "make check        fmt --check + clippy -D warnings + cargo test   <- obligatorio"
	@echo "make e2e          prueba real en Xvfb (no toca tu sesión ni tu historial), también con escala 2×"
	@echo "make focus        tarea 1.1: 20 aperturas por app abierta en tu sesión real (instancia dev, sin teclear)"
	@echo "make paste        tarea 1.2: pegado en apps reales instaladas (Xvfb aislado, perfiles temporales, sin red)"
	@echo "make capture      tarea 1.3: captura desde apps reales (capturas de pantalla, Firefox, Nemo, OnlyOffice) en Xvfb"
	@echo "make screens      tarea 1.4: en tu sesión real, abre Canela en cada monitor y esquina (instancia dev, sin clics)"
	@echo "make themes       tarea 1.5: contraste WCAG y capturas con los temas de Mint instalados (Xvfb)"
	@echo "make soak         tarea 1.6: uso intensivo acelerado en Xvfb (RAM propia estable, sin PNG huérfanos)"
	@echo "make memlog       tarea 1.6: registra cada 5 min la RAM de tu Canela instalada (resumen: scripts/mem-log.sh --report)"
	@echo "make dev          instancia DEV en primer plano con logs (io.github.canela.Canela.Devel)"
	@echo "make open-clip    (otra terminal) abre la ventana de la instancia dev; también open-emoji / open-chars"
	@echo "make install      instala la versión release para tu usuario (toca atajos y autostart)"
	@echo "make deb          paquete .deb (necesita cargo-deb)"
	@echo "make emoji-data   regenera data/emoji.tsv desde emojibase (necesita npm)"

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

# Las plantillas de packaging/ llevan @BIN@; aquí se rellenan con la ruta del paquete.
dist:
	cargo build --profile dist

deb: dist
	@command -v cargo-deb >/dev/null || { echo "Falta cargo-deb: cargo install cargo-deb"; exit 2; }
	mkdir -p $(DEB_DIR)
	sed 's|@BIN@|/usr/bin/canela|g' packaging/io.github.canela.Canela.desktop.in > $(DEB_DIR)/io.github.canela.Canela.desktop
	sed 's|@BIN@|/usr/bin/canela|g' packaging/canela-autostart.desktop.in > $(DEB_DIR)/canela-autostart.desktop
	cargo deb --no-build

emoji-data:
	scripts/update-emoji-data.sh

clean:
	cargo clean
