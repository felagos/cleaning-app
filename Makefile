# Genera el ejecutable en target/release/limpiador-windows.exe

.DEFAULT_GOAL := exe
.PHONY: exe

exe:
	cargo build --release --locked --bin limpiador-windows
	@echo Ejecutable: target/release/limpiador-windows.exe
