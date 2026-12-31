# Status

## Current

Cosmic is built on Arch by its own builder in this repository (`asimaos/asimaos-cosmic`, D77,
D90), with the same kernel (`linux`, `nvidia-open`) and base as Asima OS (KDE) and COSMIC as its
desktop. Its applications, services, engines and system files live in this repository; services
and the engine are Rust, and all its OS apps are Rust in `apps-rust/` (D87) on iced + Asima UI
(`asimaos-ui`): **Asima Updater, Initial Setup, Installer, Asima Gaming, Asima Setup, Asima App
Center, Asima OS Manager, the password dialog and Asima Rescue**. Asima Setup and App Center share
the `asimaos-appcenter` software engine; Rescue draws on the firmware framebuffer through
`asimaos-fb`, no X11/Wayland. Under `apps/` remain the shared UI assets (icons, mark) and
`DESIGN.md`. Updater passes the Updater GUI end-to-end check; the other apps render the same
screens (demo screenshots light and dark checked).

The latest built image is the **`2027.01.02`** migration build. The source is prepared for **`2027.01.03`** (not built yet): three-part versions everywhere, `MIN_FROM=2027.01.02`, canonical id `asimaos-cosmic`, and the kernel user-session disk guard. It moves Cosmic to its own source tree, the same kernel as Asima OS (KDE) and common Secure Boot/TPM/feed keys, and carries the new Asima
Updater and Asima Rescue, the native-only base tools, the device drivers, the rename of Setup Asima
to Asima Setup with the first start's app named Initial Setup, Asima Hub's Get/Open offer moved
into Asima Setup, and every Asima OS version following `YYYY.MM.N` (year, month, build number in
that month). Apps, release labels and file names show the public three-part `2027.01.02`; only the
update file and boot entries keep a fourth compatibility part (`2027.01.02.1`) so the installed
2026.12.20.1 updater, whose boot code accepts only four-part versions, installs it in place.
Updates after it use the three-part form in the boot loader too (`2027.01.03` and on), and the old
date-based scheme is dropped.

Cosmic `2027.01.02` built cleanly and passed services, lint, qmllint, screenshots and e2e checks
in December 2026. VM suites were skipped for this build at the maintainer's instruction; the
real-hardware update was confirmed on the maintainer's laptop. On 29 December 2026 the installed
Cosmic `2027.01.02` image was observed running on that laptop: COSMIC desktop, Secure Boot enabled,
TPM present, LUKS pool, `/usr` dm-verity, `/dev/kvm`, Wi-Fi and development use. The full hardware
matrix remains open.

The historical `2026.12.20.1` release (Stable 1.12.1, old Cosmic LTS name) passed every suite in
the full 20–21 December 2026 VM round: services and the shared application code, the Arch OS build,
installed-disk checks (59/59), enforced Secure Boot (18/18), TPM unlock and optional PIN (20/20),
settings reset and factory reset (8/8), own Secure Boot keys (4/4), Asima Rescue (23/23), repair
from a USB stick (4/4), encrypted and plain ISO installation (73/73 each) and Flathub/Distrobox
(4/4). The first Arch build, 2026.12.10.1, had passed the 11–13 December round as Beta 1.12. The
2026.12.15.1 files were removed on 16 December and are not reused.

**Updating in place from 2026.12.20.1:** the installed 2026.12.20.1 updater compares versions
numerically (`2027.01.02.1` is newer than `2026.12.20.1`) and accepts the four-part boot identity,
so this update installs directly with Asima Updater. The new update carries the new Secure Boot
certificate (`secureboot-cert` part) and refreshes the pcrlock policy on the first good start; the
Secure Boot key must still be approved once on the blue MokManager screen, as any new key. The
release key chain (`release-next.pub`, `chain.list`) is ready for a later key swap.

## Trust and releases

Cosmic's canonical product id is `asimaos-cosmic` (from source `2027.01.03`); the earlier
`asimaos-lts` id and `Asima OS Cosmic LTS` manifest name stay accepted as aliases by the new Updater
and Rescue. The `2027.01.03` signed manifest carries the canonical `PRODUCT_ID=asimaos-cosmic` (D88); the new
Updater and Rescue read both ids as the same flavour, while an installed `2027.01.02` updater
treats the change as a flavour switch (settings reset, files stay). Asima OS (KDE) and Cosmic refuse each other's signed updates except when a person chooses a flavour switch. Cosmic's release key is its own; Secure
Boot, TPM and feed keys are shared once by both flavours and stay outside Git. The working copies
are in mode-700 key stores; asimaos-official's encrypted archive remains the off-PC restore copy.

The `2027.01.02` migration files live flat under `os/outdated/` on SourceForge and in the single
Internet Archive item `asimaos`; regular releases use `os/latest/cosmic/` and `os/testing/cosmic/`.
The old `asimaos-lts-stable` Internet Archive item is dark and empty. The website's Download page
and Asima Hub still carry the older 2026.12.20.1 release data and will be updated with the next
regular release; Asima Hub 1.12.2 is on GitHub Releases and its SourceForge mirror is pending.
