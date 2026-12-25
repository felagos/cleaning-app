# make            executable at app/target/release/limpiador-windows.exe
# make installer  installer at app/target/installer/ (needs Inno Setup)
# make install    builds the installer and installs the application on this machine
# make landing    builds the landing page (needs Bun); then, "bun run start" in landing serves it
# make landing-dev  landing page at localhost:3000, updated as it is edited

.DEFAULT_GOAL := exe
.PHONY: exe installer install landing landing-dev

exe:
	cd app && cargo build --release --locked --bin limpiador-windows
	@echo Executable: app/target/release/limpiador-windows.exe

installer: exe
	powershell -NoProfile -ExecutionPolicy Bypass -File app/installer/build.ps1

install: exe
	powershell -NoProfile -ExecutionPolicy Bypass -File app/installer/build.ps1 -Install

landing:
	cd landing && bun install --frozen-lockfile && bun run build

landing-dev:
	cd landing && bun install --frozen-lockfile && bun run dev
