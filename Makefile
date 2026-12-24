# make            executable at target/release/limpiador-windows.exe
# make installer  installer at target/installer/ (needs Inno Setup)

.DEFAULT_GOAL := exe
.PHONY: exe installer

exe:
	cargo build --release --locked --bin limpiador-windows
	@echo Executable: target/release/limpiador-windows.exe

installer: exe
	powershell -NoProfile -ExecutionPolicy Bypass -File installer/build.ps1
