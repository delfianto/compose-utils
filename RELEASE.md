Initial proper Arch Linux package release.

## Install

```bash
sudo pacman -U compose-utils-0.3.1-1-x86_64.pkg.tar.zst
```

## Package

- Package: `compose-utils`
- Version: `0.3.1-1`
- Architecture: `x86_64`
- Installs: `/usr/bin/composectl`, `/usr/bin/compose`
- Package group: `tc`

The package belongs to the `tc` group. To hold these locally built packages at their
installed version, add this to `/etc/pacman.conf`:

```ini
IgnoreGroup = tc
```

## Contents

- `composectl` systemd service controller and `compose` Docker Compose helper.
- systemd user unit and `compose.env` example.
