# Phosphor Drivers: Privacy

- **Telemetry:** none. No analytics, no crash reporter. Nothing keeps running.
- **Network:** this app has no network code. dnf uses the network, and only when you start it from here:
  - Setting up or taking out the driver: Rocky's servers, ELRepo and EPEL.
  - Installing what another part needs: Rocky's servers, and ELRepo if the driver comes from there.
  - "Check for updates" (the version at the bottom left): the Phosphor repository.
- **After a setup**, ELRepo and EPEL are among your software sources, so dnf asks them for updates like it asks Rocky. Their settings contain `countme=1`: once a week, dnf tells them that one more PC uses them, without an ID. To stop that, set it to 0 in `/etc/yum.repos.d/elrepo.repo` and `epel.repo`.
- **NVIDIA's driver** is NVIDIA's own software, with its own terms. This app doesn't change it.
- **AI:** none inside. Phosphor Link is off by default, stays on this PC, and gives out which cards and devices are in it and how their drivers are doing. No serial numbers, names or addresses. If your model runs on another PC, that PC gets these answers.
- **The report for asking for help** leaves out names, addresses and serial numbers as far as the app can recognise them. It's shown to you and goes nowhere by itself. Read it before you share it.
- **Built-in software:** the app asks the update service that's already on the PC (fwupd) whether it knows of an update. That uses what fwupd has, and doesn't go online.
- **The QR code** holds the steps for the restart as plain text. No password, nothing about your PC.
- **The password for the blue screen** isn't stored or logged.
- **Proof:** CI runs `phosphor-drivers --selftest` with networking removed (`unshare -rn`).

What is kept, and where: [ARCHITECTURE.md](ARCHITECTURE.md). Nothing in it is private; it's which kernel and driver worked, and what this app changed.
