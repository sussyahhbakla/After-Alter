#!/bin/sh
# Installs BAE for the current user, or for all with PREFIX=/usr/local and sudo:
#   ./install.sh            BAE, its icons, its entry in the list of programs, its file types
#   ./install.sh --remove   takes them away again; plug-ins, scripts and settings stay
# (On Arch and CachyOS the package is better: pacman also installs what BAE needs.)
# 为当前用户安装 BAE：程序、图标、应用列表里的入口、文件类型。--remove 卸载，插件、脚本和设置都留着。
set -eu
here="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
prefix="${PREFIX:-$HOME/.local}"
# (An installed BAE has this file beside it, to be removed with.)
if [ -z "${PREFIX:-}" ] && [ "${here%/lib/bae}" != "$here" ]; then prefix="${here%/lib/bae}"; fi
name=io.github.felixdad.bae
home="$prefix/lib/bae"
entry="$prefix/share/applications/$name.desktop"
types="$prefix/share/mime/packages/$name.xml"
icons="$prefix/share/icons/hicolor"

refresh() {
  command -v update-mime-database >/dev/null && update-mime-database "$prefix/share/mime" >/dev/null 2>&1 || true
  command -v update-desktop-database >/dev/null && update-desktop-database "$prefix/share/applications" >/dev/null 2>&1 || true
  command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q -t "$icons" >/dev/null 2>&1 || true
}

if [ "${1:-}" = --remove ]; then
  rm -f "$prefix/bin/bae" "$entry" "$types" "$icons"/*/apps/"$name".* "$icons/scalable/apps/bae.svg"
  rm -f "$home/bae" "$home/LICENSE" "$home/README.md" "$home/install.sh"
  rm -rf "$home/ThirdPartyNotices" "$home/market" "$home/ffmpeg" "$home/manual"
  # (Not where plug-ins or scripts were put in.)
  rmdir "$home/Scripts/ScriptUI Panels" "$home/Scripts" "$home/Plug-ins" "$home" 2>/dev/null || true
  refresh
  echo "BAE is removed. / BAE 已卸载。"
  exit
fi

if [ "$here" = "$home" ]; then
  echo "BAE is installed here already. To remove it: $home/install.sh --remove"
  exit 1
fi
if [ -z "${PREFIX:-}" ] && pacman -Qq bettereffects-cachyos >/dev/null 2>&1; then
  echo "BetterEffects is installed as a package. A second copy would hide it: install the newer package instead"
  echo "(sudo pacman -U ...), or remove it first (sudo pacman -R bettereffects-cachyos)."
  exit 1
fi

mkdir -p "$home/Plug-ins" "$home/Scripts/ScriptUI Panels" "$prefix/bin" \
  "$(dirname "$entry")" "$(dirname "$types")" "$icons"
# (Beside and then renamed: a BAE that runs keeps its own file.)
cp "$here/bae" "$home/bae.new"
chmod 755 "$home/bae.new"
mv -f "$home/bae.new" "$home/bae"
cp "$here/LICENSE" "$here/README.md" "$here/install.sh" "$home/"
for folder in ThirdPartyNotices market ffmpeg manual; do
  rm -rf "${home:?}/$folder"
  if [ -d "$here/$folder" ]; then cp -R "$here/$folder" "$home/"; fi
done
ln -sf "$home/bae" "$prefix/bin/bae"
rm -f "$icons/scalable/apps/bae.svg" # its name until 0.2.14
cp -R "$here/share/icons/hicolor/." "$icons/"
cp "$here/share/mime/packages/$name.xml" "$types"
# The whole path: ~/.local/bin is not in every desktop's PATH.
sed "s|^Exec=bae |Exec=\"$home/bae\" |" "$here/share/applications/$name.desktop" > "$entry"
refresh
echo "BAE is installed: $home/bae"
echo "BAE 已安装，可以在应用列表里打开。"
echo "To remove it / 卸载: $home/install.sh --remove"

# What it is linked with, and what it opens when it starts.
missing="$(ldd "$home/bae" 2>&1 | grep 'not found' || true)"
known="$(PATH="$PATH:/usr/sbin:/sbin" ldconfig -p 2>/dev/null || true)"
for library in libvulkan.so.1 libxkbcommon.so.0 libxkbcommon-x11.so.0 libX11.so.6 libXcursor.so.1 libXi.so.6; do
  case "$known" in
    '' | *"$library "*) ;;
    *) missing="$missing
	$library" ;;
  esac
done
if [ -n "$missing" ]; then
  echo
  echo "This computer has not all that BAE needs. Install it with the system's package manager:"
  echo "这台电脑缺少 BAE 需要的库，请用系统的软件包管理器安装："
  echo "$missing"
fi
