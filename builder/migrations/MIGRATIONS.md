# Migrations

Name migration scripts `VERSION-description.sh` (for example `2027.01.03-name.sh`). Every update carries every migration since `ASIMAOS_FIRST_VERSION`, in version order. Scripts must be idempotent and preserve the backup version's ability to use the same persistent state.

No migrations exist yet for Cosmic's separate tree. The `2027.01.02` migration update moves existing Cosmic LTS installs to the shared Secure Boot and TPM keys through the update's own parts (`secureboot-cert` and the pcrlock refresh); add a step here only if a fixup needs the installed system's `/etc` or `/var`.
