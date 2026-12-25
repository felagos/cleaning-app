# make            executable at target/release/limpiador-windows.exe
# make installer  installer at target/installer/ (needs Inno Setup)
# make install    builds the installer and installs the application on this machine
# make site       landing page at target/site/index.html (needs Python 3.11)

.DEFAULT_GOAL := exe
.PHONY: exe installer install site

exe:
	cargo build --release --locked --bin limpiador-windows
	@echo Executable: target/release/limpiador-windows.exe

installer: exe
	powershell -NoProfile -ExecutionPolicy Bypass -File installer/build.ps1

install: exe
	powershell -NoProfile -ExecutionPolicy Bypass -File installer/build.ps1 -Install

site:
	python site/build.py
