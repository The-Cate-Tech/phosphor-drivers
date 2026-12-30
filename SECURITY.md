# Security

## Reporting

Please report security problems privately: open the [Security tab](https://github.com/The-Cate-Tech/phosphor-drivers/security) and choose **Report a vulnerability**. If that button isn't there, open an issue that only asks for a private contact, and leave the details out of it.

## What the root helper can and can't do

`/usr/libexec/phosphor-drivers-helper` is the only part that runs as root.

- It knows four jobs. It takes a name and at most one of two fixed values, never a command.
- Every job needs an administrator's password through polkit, every time.
- It checks for itself that the job is called for: the right card, the right system, no other driver, the newest kernel running, enough room.
- It drops the caller's environment, uses a fixed search path, and starts tools directly, without a shell.
- Going back removes only packages from its own notes, or from the source it added, whose names are the driver's.
- The kernel hook runs it as root during kernel updates. All it can do then is point the Safe Graphics entry at another installed kernel.

## What an install adds to the PC

Two software sources, EPEL and NVIDIA's, over https with their packages' signatures checked. With Secure Boot on, a signing key made on this PC, which the firmware then trusts. Its private half is in `/var/lib/dkms/mok.key`, readable only by root: whoever is root on this PC can sign kernel modules with it. That's how every self-built driver works with Secure Boot, and it's weaker than having no such key. Going back leaves the key trusted; to remove it: `sudo mokutil --delete /var/lib/dkms/mok.pub`, then restart.

## The code for the blue screen

Eight random digits, passed to the helper over a pipe, never on a command line, and not written anywhere.

## What a local AI can and can't do

Only after a person switches Phosphor Link on. It can look, and ask for a fix that Drivers itself offers at that moment. It can't send a command or choose a driver.

## How this is checked

Unit tests cover what the helper refuses. This app has had no outside security review.

## Supported versions

Only the newest release gets fixes.
