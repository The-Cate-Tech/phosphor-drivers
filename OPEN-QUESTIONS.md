# Phosphor Drivers: Open questions

Each answer moves into [DECISIONS.md](DECISIONS.md) as a new numbered entry, and is deleted here.

1. ELRepo or NVIDIA's own source for the driver? Both sides are in D12. 0.1.0 uses ELRepo.
2. Should Phosphor Petra Installer hand the NVIDIA step over to Drivers, so there's one way and not two? Today it uses NVIDIA's source when Secure Boot is off (D12).
3. Should Phosphor Doctor point to Drivers when a card has no driver? It names Petra Installer now.
