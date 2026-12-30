## What the root helper can and can't do

`/usr/libexec/phosphor-drivers-helper` is the only part that runs as root.

- It knows six jobs: set up the driver, install what one other part needs, hand over a Secure Boot key, add or remove Safe Graphics, take the driver out, choose the kernel that starts. It never takes a command, a package name or an address. systemd starts it once after each start of the PC, only to look and write down what it saw.
- Each job needs an administrator's password through polkit, every time.
- It works the setup out by itself and compares it with the one that was shown. If they differ, it stops.
- For another part it takes only the part's id, looks at the PC again and finds the packages in its own tables.
- If a setup fails, it puts everything back.
- The packages come from ELRepo and EPEL. Their signing keys arrive in packages signed by Rocky, and still have to match the fingerprints in this program before rpm gets them. The same goes for ELRepo's Secure Boot key.
- It gives dnf one "yes". If dnf asks whether to trust any other signing key, that gets no answer, which means no.
- It drops the caller's environment, uses a fixed search path, and starts tools without a shell.

The window refuses to run as root.

## Secure Boot

- Secure Boot stays on. This app never switches it off and never suggests it.
- Trusting ELRepo's key means: this PC may load any kernel part ELRepo signs, not only NVIDIA's. That is the price of a ready-built driver. To take the trust back: `sudo mokutil --delete /etc/pki/elrepo/SECURE-BOOT-KEY-elrepo.org.der`, then restart and confirm.
- The password for the blue screen goes to the helper and to `mokutil` through standard input, never on a command line. It isn't stored, logged or put in the QR code. The firmware keeps a hash of it until the restart.
- Without a person at the blue screen, nothing is trusted.

## How this is checked

Unit tests cover what the helper refuses. A weekly scan looks for leaked secrets (gitleaks) and dependencies with known vulnerabilities (OSV-Scanner). This app has had no outside security review.

## Supported versions

Only the newest release gets fixes.
