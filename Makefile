# Builds the executable at target/release/limpiador-windows.exe

.DEFAULT_GOAL := exe
.PHONY: exe

exe:
	cargo build --release --locked --bin limpiador-windows
	@echo Executable: target/release/limpiador-windows.exe
