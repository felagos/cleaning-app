# make            executable at app/target/release/limpiador-windows.exe
# make installer  installer at app/target/installer/ (needs Inno Setup)
# make install    builds the installer and installs the application on this machine
# make release    uploads the installer to GitHub as a draft, raising the version first if it is needed (needs gh)
# make landing    builds the landing page (needs Bun)
# make landing-start  builds it and serves the result at localhost:3001; another port with PORT=8080
# make landing-dev  landing page at localhost:3000, updated as it is edited

.DEFAULT_GOAL := exe
.PHONY: exe installer install release landing landing-start landing-dev

# Not the one of landing-dev, so that both can be open.
PORT ?= 3001

# The executable is published: without this, it would carry the paths of the user who builds it. It is the encoded
# variable because it admits spaces in the path. The symbols, which also have them, are removed in app/Cargo.toml.
exe: export CARGO_ENCODED_RUSTFLAGS = --remap-path-prefix=$(USERPROFILE)=~
exe:
	cd app && cargo build --release --locked --bin limpiador-windows
	@echo Executable: app/target/release/limpiador-windows.exe

installer: exe
	powershell -NoProfile -ExecutionPolicy Bypass -File app/installer/build.ps1

install: exe
	powershell -NoProfile -ExecutionPolicy Bypass -File app/installer/build.ps1 -Install

# The script builds the installer, after deciding the version.
release:
	powershell -NoProfile -ExecutionPolicy Bypass -File app/installer/release.ps1

landing:
	cd landing && bun install --frozen-lockfile && bun run build

landing-start: landing
	cd landing && bun run start -H localhost -p $(PORT)

landing-dev:
	cd landing && bun install --frozen-lockfile && bun run dev
