# make            executable at app/target/release/limpiador-windows.exe
# make installer  installer at app/target/installer/ (needs Inno Setup)
# make install    builds the installer and installs the application on this machine
# make site       landing page at target/site/index.html (needs Python 3.11)

.DEFAULT_GOAL := exe
.PHONY: exe installer install site

exe:
	cd app && cargo build --release --locked --bin limpiador-windows
	@echo Executable: app/target/release/limpiador-windows.exe

installer: exe
	powershell -NoProfile -ExecutionPolicy Bypass -File app/installer/build.ps1

install: exe
	powershell -NoProfile -ExecutionPolicy Bypass -File app/installer/build.ps1 -Install

site:
	python site/build.py
