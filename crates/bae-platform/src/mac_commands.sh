#!/bin/sh
# What scripts made for a Mac start with system.callSystem, done with the programs of a Linux
# desktop. The name this is started by says what it has to do (mac_commands.rs).
me=${0##*/}
has() { command -v "$1" >/dev/null 2>&1; }
fail() {
  printf '%s: %s\n' "$me" "$*" >&2
  exit 1
}

# A page, a file or a folder in the program the desktop has for it. Not waited for: some of
# those programs end only when the user closes them.
show() {
  case $1 in
    *://* | mailto:*) ;;
    *) [ -e "$1" ] || fail "The file $1 does not exist." ;;
  esac
  has xdg-open || fail "xdg-open is not installed."
  xdg-open "$1" </dev/null >/dev/null 2>&1 &
}

# Selected in the file manager; one that cannot do that opens the folder.
reveal() {
  [ -e "$1" ] || fail "The file $1 does not exist."
  path=$(realpath -s -- "$1")
  uri=file://$(printf %s "$path" | od -An -v -tx1 | tr -d '\n' | sed 's/ 2f/\//g; s/ \(..\)/%\1/g')
  dbus-send --session --print-reply --dest=org.freedesktop.FileManager1 \
    /org/freedesktop/FileManager1 org.freedesktop.FileManager1.ShowItems \
    "array:string:$uri" string: >/dev/null 2>&1 || show "$(dirname -- "$path")"
}

copy() {
  if [ -n "${WAYLAND_DISPLAY-}" ] && has wl-copy; then
    wl-copy >/dev/null 2>&1
  elif [ -n "${DISPLAY-}" ] && has xclip; then
    xclip -selection clipboard >/dev/null 2>&1
  elif [ -n "${DISPLAY-}" ] && has xsel; then
    xsel --clipboard --input >/dev/null 2>&1
  else # Plasma's own clipboard
    busctl --user call org.kde.klipper /klipper org.kde.klipper.klipper \
      setClipboardContents s "$(cat)" >/dev/null 2>&1
  fi || fail "The clipboard needs wl-clipboard or xclip."
}

paste() {
  if [ -n "${WAYLAND_DISPLAY-}" ] && has wl-paste; then
    wl-paste --no-newline 2>/dev/null || true # (Nothing is in it.)
  elif [ -n "${DISPLAY-}" ] && has xclip; then
    xclip -selection clipboard -out 2>/dev/null || true
  elif [ -n "${DISPLAY-}" ] && has xsel; then
    xsel --clipboard --output 2>/dev/null || true
  else
    text=$(dbus-send --session --print-reply=literal --dest=org.kde.klipper /klipper \
      org.kde.klipper.klipper.getClipboardContents 2>/dev/null) ||
      fail "The clipboard needs wl-clipboard or xclip."
    printf %s "${text#   }"
  fi
}

play() {
  case $1 in
    /System/Library/Sounds/*) # a Mac's own: what this desktop has for something that is done
      for sound in ocean/stereo/completion-success freedesktop/stereo/complete; do
        [ -e "/usr/share/sounds/$sound.oga" ] && set -- "/usr/share/sounds/$sound.oga" && break
      done ;;
  esac
  [ -e "$1" ] || fail "The file $1 does not exist."
  for player in pw-play paplay; do
    has $player && exec $player "$1"
  done
  has ffplay && exec ffplay -nodisp -autoexit -loglevel error "$1"
  fail "No program to play sounds is installed (pw-play, paplay or ffplay)."
}

# Of AppleScript only single commands, each with a text in quotes.
said=
# The last text in quotes that comes after "$1".
text_after() {
  printf %s "$said" | tr '\n' '\r' |
    sed -n 's/.*'"$1"'[^"]*"\(\([^"\\]\|\\.\)*\)".*/\1/p' | sed 's/\\\(.\)/\1/g' | tr '\r' '\n'
}

dialog() {
  text=$(text_after 'display [a-z]*')
  title=$(text_after 'with title')
  # The last button is the one that stands for "yes".
  buttons=$(printf %s "$said" | tr '\n' ' ' | sed -n 's/.*buttons *{\([^}]*\)}.*/\1/p')
  yes=$(printf %s "$buttons" | sed 's/.*"\([^"]*\)" *$/\1/')
  no=$(printf %s "$buttons" | sed -n 's/^ *"\([^"]*\)" *, *"[^"]*" *$/\1/p')
  case $buttons in
    "") yes=OK no=Cancel ;;
    *,*,*) fail "A dialog has two buttons at most here." ;;
  esac
  answer=
  case $said in
    *"default answer"*)
      first=$(text_after 'default answer')
      if has kdialog; then
        answer=$(kdialog --title "$title" --inputbox "$text" "$first" 2>/dev/null)
      elif has zenity; then
        answer=$(zenity --entry --title="$title" --text="$text" --entry-text="$first" 2>/dev/null)
      else
        fail "Dialogs need kdialog or zenity."
      fi && pressed=$yes || pressed=$no
      answer=", text returned:$answer" ;;
    *)
      if has kdialog && [ -z "$no" ]; then
        kdialog --title "$title" --ok-label "$yes" --msgbox "$text" 2>/dev/null
      elif has kdialog; then
        kdialog --title "$title" --yes-label "$yes" --no-label "$no" --yesno "$text" 2>/dev/null
      elif has zenity && [ -z "$no" ]; then
        zenity --info --title="$title" --no-markup --ok-label="$yes" --text="$text" 2>/dev/null
      elif has zenity; then
        zenity --question --title="$title" --no-markup --ok-label="$yes" --cancel-label="$no" \
          --text="$text" 2>/dev/null
      else
        fail "Dialogs need kdialog or zenity."
      fi && pressed=$yes || pressed=$no ;;
  esac
  [ "$pressed" != Cancel ] || fail "execution error: User canceled. (-128)"
  printf 'button returned:%s%s\n' "${pressed:-$yes}" "$answer"
}

apple_script() {
  while [ $# -gt 0 ]; do
    case $1 in
      -e) said="$said${2-}
"
        shift ;;
      -l | -s) shift ;;
      -?*) ;;
      *) break ;;
    esac
    [ $# -eq 0 ] || shift
  done
  [ -n "$said" ] || said=$(cat -- "${1:--}")
  # Which command it is says what stands outside of the quotes.
  case $(printf %s "$said" | tr '\n' ' ' | sed 's/"\([^"\\]\|\\.\)*"/""/g') in
    *"administrator privileges"*) fail "Rights of an administrator are not asked for." ;;
    *"&"*) ;; # texts put together, which only AppleScript can
    *'do shell script ""'*) exec /bin/sh -c "$(text_after 'do shell script')" ;;
    *'display notification ""'*)
      has notify-send || fail "notify-send is not installed."
      title=$(text_after 'with title')
      notify-send -- "${title:-After Effects}" "$(text_after 'display notification')"
      return ;;
    *'display dialog ""'* | *'display alert ""'*) dialog && return ;;
    *'open location ""'*) show "$(text_after 'open location')" && return ;;
    *'set the clipboard to ""'*) text_after 'set the clipboard to' | copy && return ;;
    *'reveal '*'POSIX file ""'*) reveal "$(text_after 'POSIX file')" && return ;;
    *'open '*'POSIX file ""'*) show "$(text_after 'POSIX file')" && return ;;
    *"the clipboard"*) paste && return ;;
  esac
  fail "AppleScript cannot run on Linux: $said"
}

case $me in
  open)
    how=show app=
    while [ $# -gt 0 ]; do
      case $1 in
        -R) how=reveal ;;
        -a | -b) app=${2-} && shift ;;
        --args) set -- ;;
        -?*) ;;
        *) $how "$1" && app= ;;
      esac
      [ $# -eq 0 ] || shift
    done
    [ -z "$app" ] || fail "Unable to find application named '$app'" ;;
  pbcopy) copy ;;
  pbpaste) paste ;;
  afplay)
    file=
    while [ $# -gt 0 ]; do
      case $1 in
        -v | -t | -r | -q | --volume | --time | --rate | --rQuality) shift ;;
        -?*) ;;
        *) file=$1 ;;
      esac
      [ $# -eq 0 ] || shift
    done
    play "$file" ;;
  osascript) apple_script "$@" ;;
esac
