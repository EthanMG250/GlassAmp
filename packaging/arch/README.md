# Arch Linux packaging

| Folder | Package | Use it when |
|---|---|---|
| `local/` | `glassamp-local` | you have the source checked out and want a pacman package right now |
| `.` | `glassamp` | a tagged release exists on GitHub (`v1.0`) — this is what goes on the AUR |
| `git/` | `glassamp-git` | you want the latest commit |

```bash
# from a checkout
cd packaging/arch/local
makepkg -si                       # builds + installs (pacman asks for sudo)
# or only build:  makepkg -f   ->  glassamp-local-1.0-1-x86_64.pkg.tar.zst
sudo pacman -U glassamp-local-1.0-1-x86_64.pkg.tar.zst
```

Build dependencies: `sudo pacman -S --needed base-devel rust`.
GitHub Actions builds the `.pkg.tar.zst` for every release tag and attaches it to the release.

## Publishing to the AUR
1. Make sure the `v1.0` tag exists on GitHub and set `_owner` in `PKGBUILD`.
2. `cd packaging/arch && updpkgsums && makepkg --printsrcinfo > .SRCINFO`
3. `git clone ssh://aur@aur.archlinux.org/glassamp.git`, copy `PKGBUILD` + `.SRCINFO`, commit, push.
(Same with `git/PKGBUILD` for `glassamp-git`.)
