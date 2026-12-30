Refresh Cargo dependencies and ship speed-optimized builds of composectl. The package includes the compose alias and systemd user unit.

## Arch Linux packages

| CPU tier | Asset suffix |
| --- | --- |
| Baseline x86-64 | `-x86_64.pkg.tar.zst` |
| x86-64-v3 | `-x86_64_v3.pkg.tar.zst` |
| x86-64-v4 | `-x86_64_v4.pkg.tar.zst` |
| AMD Zen 4 | `-znver4-x86_64_v4.pkg.tar.zst` |
| AMD Zen 5 | `-znver5-x86_64_v4.pkg.tar.zst` |

Choose the baseline package for stock Arch with its default architecture configuration. Use `pacman -U` with the package for your configured architecture. Verify your download with `SHA256SUMS`.

[Full changelog](https://github.com/delfianto/compose-utils/compare/v0.3.1...v0.3.2)

Build profile. Rust 1.101.0 at optimization level 3, one codegen unit, fat LTO, and Clang/LLD 23.1.7. Each package was installed and smoke-tested in a disposable Arch environment.
