export WINEDEBUG=-all WINEDLLOVERRIDES="winemenubuilder.exe=d;mscoree=;mshtml=" LANG=C.UTF-8 LC_ALL=C.UTF-8
export BAE_HOME=$R/home VK_LOADER_DRIVERS_SELECT='*lvp*' MALLOC_ARENA_MAX=2 BAE_WARM_EFFECTS=0 BAE_LANG=en
unset TMPDIR DISPLAY WAYLAND_DISPLAY
BAE=$R/bin/debug/bae RUNNER=$R/bin/debug/bae-aex-runner.exe
SAMPLES=/home/user/w/aex-real/target/x86_64-pc-windows-gnu/debug/examples
