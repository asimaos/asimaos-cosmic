# Architecture

Asima OS Cosmic is built on Arch's packages by its own builder in this repository (D77, D90): the
same trust and storage model, the same kernel (`linux` + `nvidia-open`), its own apps and services
(built Rust-first), COSMIC as the desktop, and its own release signing key. The Secure Boot, TPM
and feed keys are shared with Asima OS (KDE). Cosmic's canonical product id is `asimaos-cosmic`; the
earlier `asimaos-lts` id stays accepted as an alias; from `2027.01.03` the signed manifest carries
the canonical `PRODUCT_ID=asimaos-cosmic` (D85, D88).

```text
Arch packages (snapshot) + COSMIC
                    ↓
        immutable EROFS /usr + dm-verity
                    ↓
 mkinitcpio/systemd initramfs → asimaos-early-mount
                    ↓
 /etc overlay + Btrfs @var/@home/@slots and data subvolumes
```

The UKI embeds `linux`, the generic initramfs, the OS version and the dm-verity root hash. Secure
Boot uses Fedora's Microsoft-signed shim (as Asima OS), then the signed systemd-boot and UKIs;
NVIDIA's open modules (`nvidia-open`) and the extra modules of stage 16 are signed with the shared
Secure Boot key. `.aosupd` carries the complete image and boot components and Asima Rescue, signed
with Cosmic's release key.

Its package base is the same as Asima OS (KDE)'s (`builder/shared.conf`, D77, D79): the same kernel and base plus
the native tools that sandboxes can't provide (the kernel's headers and DKMS, bpftrace, hardware
and firmware tools, virt-install, qemu-user-static, network/storage/diagnostics and the GVFS
backends) and the device drivers and control of x86/x86_64 hardware (D80): vendor platform
drivers, ASUS/Razer/TUXEDO/System76 laptop control, Surface/Wacom tablets, racing-wheel and
controller drivers, printer/scanner drivers, monitor/TV tools and the camera stack. Downloadable
programs (Android apps, Node, Python, Conda and the other App Center kinds) stay outside the image.

The update manifest carries signed `PRODUCT_ID=asimaos-cosmic` from `2027.01.03` (D88). It uses the same `.aosupd` file type
as Asima OS; either flavour's update is accepted by Asima Updater and Asima Rescue after the person
confirms, including other builders' keys, unsigned files and switching flavour (which resets the
settings and removes the old version after the first good start). Only damaged files and broken
keys are refused.

**Disk guard (D73/D86):** Cosmic uses the same read-only `/usr`, mounted-device restriction, userspace
`asimaos-guard` and kernel user-session device policy as Asima OS (KDE) (`user-.slice.d/20-asimaos-disk-guard.conf`):
a process in a person's session can read block devices but cannot open them for writing; the live
ISO overrides the policy for its RAM session, and Asima OS's own system services remain the trusted
privileged path.

## What is COSMIC's

- **The login screen** is COSMIC's (greetd). `asimaos-greetd` runs greetd with a copy of COSMIC's configuration
  in /run: its own PAM service, `cosmic-greeter` (face sign-in at the login screen, as at Asima OS's; Arch's
  package otherwise uses the general `login` service), and a one-time sign-in for the first start's set-up (D59),
  "Switch to game mode" and "Start in game mode" (D55), from the same sign-in files as Asima OS's login manager
  reads. The live session signs `live` in the same way.
- **The lock screen** is COSMIC's. It uses the general `login` PAM service, where Asima OS's face module asks
  "Password, or press Enter for your face or fingerprint" (D72): Enter looks for the face, then the finger; a
  typed password works as before. Face and fingerprint are offered only when they are set up and turned on for
  unlocking, and never before the person has signed in with the password since the start. **The password
  dialog** for administrator tasks is COSMIC's (cosmic-osd) and takes the password only.
- **Other Qt apps** follow COSMIC's dark mode, fonts, icons and colours and use its file dialogs through CuteCosmic, a
  Qt platform theme that loads by itself in a COSMIC session. Arch doesn't ship it: stage 12 builds it from a
  pinned AUR revision (`ASIMAOS_CUTECOSMIC_AUR`), once for each qt6-base version, as it uses Qt's private parts.
  The Asima OS apps are all Rust (iced + `asimaos-ui`) in `apps-rust/`; they keep their own look and
  follow COSMIC's dark mode.
- **The first start's set-up** runs in COSMIC's compositor until it is done; the installer is the same graphical
  installer as Asima OS's, and the keyboard follows COSMIC's own setting.
- **Reset settings** puts COSMIC's settings (`~/.config/cosmic`, `~/.local/share/cosmic`) aside and keeps the
  person's keyboard layout.

## A good start

A start of a version on trial counts as good only once the shared health checks pass (`asimaos-health`):
`asimaos-core-health.service` (`/usr` verified by dm-verity, the `/etc` overlay, the Btrfs pool, the security
modules) and `asimaos-desktop-health.service` (COSMIC's login screen up on seat0 for 15 seconds), both before
`boot-complete.target`; a trial start that hasn't completed after 15 minutes restarts. The sign-in safety net
(`asimaos-desktop-check`) watches COSMIC's compositor, panel and session after an update.
