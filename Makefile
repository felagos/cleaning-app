# make            executable at target/release/limpiador-windows.exe
# make installer  installer at target/installer/ (needs Inno Setup)
# make install    builds the installer and installs the application on this machine

.DEFAULT_GOAL := exe
.PHONY: exe installer install

exe:
	cargo build --release --locked --bin limpiador-windows
	@echo Executable: target/release/limpiador-windows.exe

installer: exe
	powershell -NoProfile -ExecutionPolicy Bypass -File installer/build.ps1

install: exe
	powershell -NoProfile -ExecutionPolicy Bypass -File installer/build.ps1 -Install
