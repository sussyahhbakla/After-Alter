#!/usr/bin/env bash
# Makes the package for CachyOS and Arch, to be installed with `sudo pacman -U <file>`:
#   tools/linux/package.sh                 builds the release, packs it and looks at the result
#   tools/linux/package.sh --from ARCHIVE  packs a BAE-<version>-x86_64-linux.tar.gz that is there
#   tools/linux/package.sh --only-build    only builds it (`cargo xtask dist`)
#   tools/linux/package.sh --version       only says which version the package gets
# Options:
#   --out FOLDER   where everything goes. Without it: <target folder>/package, where nothing of
#                  earlier runs stays but their .debug files
#   --fat-lto      optimizes the whole program in one piece as Cargo.toml says. Without it: in
#                  pieces, which takes less time and memory (about 5 GB of it, 5 GB on the disk
#                  and up to half an hour on four cores)
# There it puts the package, the archive for systems without pacman, SHA256SUMS and a file .debug that
# names what a crash report lists (tools/crash/symbolize.py). That one is not installed. It fits this
# build alone: keep it for as long as somebody uses the package.
#
# Needs on CachyOS and Arch: sudo pacman -S --needed base-devel git lld alsa-lib fontconfig rust
# (not `rust` where rustup is). On Ubuntu and Debian, besides what BAE is built with:
# sudo apt install makepkg fakeroot libarchive-tools zstd. It may run as root in a container.
set -euo pipefail
tree="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

say() { printf '\n== %s\n' "$*"; }
fail() { printf 'package.sh: %s\n' "$*" >&2 && exit 1; }
has() {
  local tool missing=()
  for tool in "$@"; do command -v "$tool" >/dev/null || missing+=("$tool"); done
  ((${#missing[@]} == 0)) || fail "not installed: ${missing[*]} (the beginning of $0 says how)"
}

from='' out='' only='' fat=''
while (($#)); do
  case "$1" in
    --from)
      [[ -f ${2:-} ]] || fail "--from needs an archive${2:+: $2 is none}"
      from="$(realpath "$2")" && shift
      ;;
    --out)
      [[ -n ${2:-} ]] || fail '--out needs a folder'
      mkdir -p "$2" && out="$(realpath "$2")" && shift
      ;;
    --only-build) only=build ;;
    --version) only=version ;;
    --fat-lto) fat=1 ;;
    *) sed -n '2,/^[^#]/s/^# \{0,1\}//p' "$0" && exit $([[ $1 == -h || $1 == --help ]] && echo 0 || echo 2) ;;
  esac
  shift
done

# When it was committed what BAE is made of, or now if there are changes since.
changed="$(git -C "$tree" status --porcelain 2>/dev/null || echo 'not known')"
when="$(git -C "$tree" show -s --format=%ct HEAD 2>/dev/null || true)"
[[ -z $changed && -n $when ]] || when="$(date +%s)"
# The program's version and that time: it grows with every change, and is right as well in a clone
# that has not all of the history, where the commits cannot be counted.
base="$(sed -n '/^\[workspace\.package\]/,/^\[/s/^version *= *"\(.*\)"/\1/p' "$tree/Cargo.toml")"
if [[ -n $from ]]; then
  base="$(basename "$from")" && base="${base#BAE-}" && base="${base%-x86_64-linux.tar.gz}"
fi
version="$base.r$(date -u -d "@$when" +%Y%m%d.%H%M)"
# (The PKGBUILD that builds and packs asks for it first, and says it when it builds.)
[[ -n $from ]] || version="${BAE_PACKAGE_VERSION:-$version}"
[[ $version =~ ^[0-9]+(\.[0-9]+)+\.r[0-9.]+$ ]] || fail "$version is no version"
if [[ $only == version ]]; then
  echo "$version"
  exit
fi

target="${CARGO_TARGET_DIR:-$tree/target}"
if [[ -z $from ]]; then
  has cargo git objcopy curl tar xz
  [[ -z $changed ]] || echo "note: with changes that are not committed"
  say "builds BAE $base"
  # (makepkg.conf and rust.conf set these: for this computer's processor, and against the sizes that
  # Cargo.toml chooses.)
  unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CFLAGS CXXFLAGS CPPFLAGS LDFLAGS
  # The program says it as its version.
  export BAE_PACKAGE_VERSION="$version"
  # A BAE that brings itself up to date, from elsewhere.
  unset BAE_UPDATE_KEY BAE_UPDATE_RELEASES
  if [[ -z $fat ]]; then
    export CARGO_PROFILE_RELEASE_LTO=thin CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
  fi
  # rustc of rustup links with an LLD of its own. A distribution's may not.
  if command -v ld.lld >/dev/null; then
    export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS='-Clink-arg=-fuse-ld=lld'
  fi
  cd "$tree"
  target="$(cargo metadata --format-version 1 --no-deps | grep -o '"target_directory":"[^"]*"' | cut -d'"' -f4)"
  cargo xtask dist
  from="$target/dist/BAE-$base-x86_64-linux.tar.gz"
  [[ $only != build ]] || exit 0
fi
has makepkg fakeroot bsdtar zstd

work="$(mktemp -d "${TMPDIR:-/tmp}/bae-package.XXXXXX")"
trap 'rm -rf "$work"' EXIT
mkdir "$work/out" "$work/inside"
cp "$from" "$work/"
# What the program in it says it is: the number of a package, or nothing but BAE's version.
program="BAE-$base-x86_64-linux/bae"
bsdtar -xf "$from" -C "$work" "$program"
says="$(BAE_HOME="$work/home" "$work/$program" --version 2>/dev/null | cut -d' ' -f2 || true)"
rm -r "${work:?}/${program%/*}"
[[ $says == "$base" ]] || version="$says"
[[ $version == "$base".r+([0-9.]) ]] || fail "the program says it is $says"

say "packs bettereffects-cachyos $version"
sum="$(sha256sum "$from" | cut -d' ' -f1)"
sed -e "s/^pkgver=.*/pkgver=$version/" -e "s/^sha256sums=.*/sha256sums=('$sum')/" \
  "$tree/packaging/arch/ready/PKGBUILD" >"$work/PKGBUILD"
# Not the computer's own settings: the package is the same wherever it is made.
cat >"$work/makepkg.conf" <<'END'
CARCH=x86_64
CHOST=x86_64-pc-linux-gnu
BUILDENV=(!distcc !color !ccache !check !sign)
OPTIONS=()
INTEGRITY_CHECK=(sha256)
PKGEXT=.pkg.tar.zst
SRCEXT=.src.tar.gz
COMPRESSZST=(zstd -c -T0 -19 -)
END
makepkg=(env -i "PATH=$PATH" "HOME=$work" LANG=C.UTF-8 "PKGDEST=$work/out" "SOURCE_DATE_EPOCH=$when")
# (Ubuntu's asks pacman what is installed, and there is nothing that pacman knows.)
[[ -d /var/lib/pacman ]] || makepkg+=(PACMAN=true)
makepkg+=(makepkg --config "$work/makepkg.conf" --nodeps --noconfirm)
if ((EUID == 0)); then
  # makepkg refuses to work as root. So it does as nobody.
  chown -R 65534:65534 "$work"
  makepkg=(setpriv --reuid=65534 --regid=65534 --clear-groups "${makepkg[@]}")
fi
(cd "$work" && "${makepkg[@]}")
package="$(echo "$work"/out/bettereffects-cachyos-*.pkg.tar.zst)"
[[ -f $package ]] || fail "makepkg made no package"

say "looks at the package"
bsdtar -xf "$package" -C "$work/inside"
inside="$work/inside"
info="$(<"$inside/.PKGINFO")"
for line in "pkgname = bettereffects-cachyos" "pkgver = $version-1" "arch = x86_64" \
  "depend = libasound.so=2-64" "depend = libfontconfig.so=1-64" "depend = ffmpeg"; do
  grep -qxF "$line" <<<"$info" || fail ".PKGINFO does not say: $line"
done
others="$(cd "$inside" && find . -mindepth 1 -maxdepth 1 ! -name usr ! -name '.*INFO' ! -name .MTREE)"
[[ -z $others ]] || fail "it has more than /usr: $others"
bae="$inside/usr/lib/bae"
for file in usr/bin/bae usr/lib/bae/market/catalog.signed \
  usr/lib/bae/ffmpeg/lib/lib{avutil.so.60,swresample.so.6,avcodec.so.62,avformat.so.62} \
  usr/share/applications/io.github.felixdad.bae.desktop \
  usr/share/mime/packages/io.github.felixdad.bae.xml \
  usr/share/icons/hicolor/{16x16,48x48,256x256}/apps/io.github.felixdad.bae.png \
  usr/share/icons/hicolor/scalable/apps/io.github.felixdad.bae.svg \
  usr/share/licenses/bettereffects-cachyos/{LICENSE,ThirdPartyNotices/FFmpeg.txt} \
  usr/share/doc/bettereffects-cachyos/index.html \
  usr/share/licenses/bettereffects-cachyos/FFmpeg-{LICENSE,GPL-3.0}.txt; do
  [[ -f $inside/$file ]] || fail "$file is missing"
done
! ldd "$bae/bae" | grep 'not found' || fail "bae is linked with libraries that are not here"
! LD_LIBRARY_PATH="$bae/ffmpeg/lib" ldd "$bae"/ffmpeg/lib/*.so.? | grep 'not found' ||
  fail "FFmpeg's libraries need more than there is"
said="$(BAE_HOME="$work/home" "$inside/usr/bin/bae" --version 2>/dev/null)"
[[ $said == "bae $says "* ]] || fail "it says it is: $said"
plugins="$(BAE_HOME="$work/home" "$inside/usr/bin/bae" plugin list 2>/dev/null)"
grep -q org.bae. <<<"$plugins" || fail "it does not find the plug-ins that come with it"
# (Of the folders that a build can leave in it, not "$HOME/": "/root/" is in it by chance.)
{ grep -aoF -e "$HOME/.cargo/" -e "$tree/" -e "$target/" "$bae/bae" || true; } | sort -u |
  sed 's/^/note: the program names /'
echo "$said, $(find "$inside/usr" -type f | wc -l) files, for glibc" \
  "$(objdump -T "$bae/bae" | grep -o 'GLIBC_2\.[0-9]*' | sort -uV | tail -1 | cut -d_ -f2) and newer"

if [[ -z $out ]]; then
  out="$target/package" && mkdir -p "$out"
  find "$out" -mindepth 1 -maxdepth 1 ! -name '*.debug' -exec rm -rf {} +
fi
files=("$(basename "$package")" "$(basename "$from")")
install -m644 "$package" "$work/${files[1]}" "$out/"
# (`cargo xtask dist` writes it with the archive, and replaces it with the next one of that version.)
symbols="${from%.tar.gz}.debug"
if [[ -f $symbols ]]; then
  files+=("bettereffects-cachyos-$version.debug")
  install -m644 "$symbols" "$out/${files[2]}"
else
  echo "note: crash reports of this package cannot be read: there is no $symbols"
fi
(cd "$out" && sha256sum "${files[@]}" >SHA256SUMS && ls -l "${files[@]}")
say "done: sudo pacman -U $out/${files[0]}"
