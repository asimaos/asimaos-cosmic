# Contributing to Asima OS Cosmic

Thank you for helping. Asima OS Cosmic is an image-based Arch Linux system with COSMIC, built
Rust-first. Asima OS (KDE) (KDE Plasma, the same kernel and base) is its own product in its own
repository, [`asimaos/asimaos-kde`](https://github.com/asimaos/asimaos-kde); each product has its
own apps, services, builder and test tree. Every version is one signed image, updates are one
file, and the person at the computer never has to repair it.

## Before you start

- Read the [project decisions](https://github.com/asimaos/asimaos-kde/blob/main/docs/decisions.md).
  They hold the project's decisions and win wherever other documents disagree. Changing one of
  them is a conversation first, not a pull request.
- [`docs/architecture.md`](docs/architecture.md) explains how the system fits together,
  [`apps/DESIGN.md`](apps/DESIGN.md) how the apps look and talk to their services, and
  [`docs/status.md`](docs/status.md) what works today.
- This repository is published from the project's private working repository, so a pull request
  isn't merged here directly: its change is applied there with you as its author, and appears here
  with the next publish; the pull request is then closed with a note.
- Contributions are under the [GPL-3.0-or-later](LICENSE), like the rest. No sign-off line or extra
  agreement is needed.

## Building and testing

[`docs/building.md`](docs/building.md) has the full details. Everything runs in rootless Podman
containers, without sudo. From the repository root:

```bash
./build.sh                                           # build the whole OS
./test.sh services                                   # service tests and each app against its service
./builder/apps-build.sh screenshots [APP]            # every screen, light and dark
python3 testbed/boot-test.py --iso                   # install from the ISO in QEMU
```

Run one container or virtual machine at a time. A change to an app is checked from its screenshots,
light and dark. Long builds and VM tests should run as user units
(`systemd-run --user --unit=asimaos-build --collect --working-directory="$PWD" ./build.sh`).

## The rules that keep it working

- **Honest about limits.** No control that does nothing; a feature that isn't ready says so.
- **Plain words first** in everything people read: "the start menu", "go back to this version".
  British spelling. Technical detail goes into subtitles.
- **Similar jobs together in one app** (D57): a new feature goes into the app that already does
  similar work. Apps never need root; their service does the root work behind polkit.
- **Secrets never on a command line**, only through stdin or the environment.
- **Rust:** `cargo fmt` and `cargo clippy` stay clean for `services/` and `apps-rust/`.
- **Docs change with behaviour, and each fact lives in one place:** how the system works in
  `docs/architecture.md`, the apps and their services in `apps/DESIGN.md`, tests and their results
  in `docs/status.md`. Project-wide plans are in the
  [KDE repository's roadmap](https://github.com/asimaos/asimaos-kde/blob/main/docs/roadmap.md);
  other documents link there instead of repeating facts.
- **Credit where it's due.** A project Asima OS starts to use goes into [`CREDITS.md`](CREDITS.md).

## Never

- Commit keys. The release, Secure Boot and TPM keys of a build (`build/keys`) are never in this
  repository; the push guard refuses them.
- Add a package to the image without a reason that fits D28 (only what must run natively).

## Conduct

Everyone here follows the [code of conduct](CODE_OF_CONDUCT.md); [GOVERNANCE.md](GOVERNANCE.md)
says who decides and how a version is released.

## Reporting a security problem

Please don't open a public issue: [SECURITY.md](SECURITY.md) says how to report it privately.
