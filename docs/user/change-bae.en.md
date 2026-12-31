# Have your AI change BAE

[中文](change-bae.md)

Give your AI (Claude Code, Codex, Cursor) the address of this page and say what you want changed. The rest is written for it.

## First: does BAE itself have to change?

Most ideas need no change to BAE. A plug-in or a script lives outside of it, stays when BAE is updated, and works for others as it is.

| What you want | Make it | Start here (in Chinese) |
| --- | --- | --- |
| A new effect or transition | An effect plug-in: a manifest and a shader | [Quick start](../plugins/quickstart.md) |
| Change many layers, repeat a task, add a menu command | A script, written as for After Effects | [Scripts](../plugins/scripting.md) |
| A small panel with buttons | A script panel, or an extension panel made of a web page | [Scripts](../plugins/scripting.md), [extensions](../plugins/cep.md) |
| A set of animation you use often | An animation preset | [Animation presets](animation-presets.md) |
| Other colors for the interface | A skin | [Skins](../ui/skins.md) |
| Let the AI work in your project | No code: connect it | [Connect an AI](../agent-guide/connect-claude-code.md) |

Go on only for what a plug-in cannot reach: BAE's own interface, playback, export, or how files are read and written.

## Changing BAE itself

1. Fork [BetterEffects](https://github.com/FELIXDAD/BetterEffects) on GitHub and branch from the tag of **the version you have installed** (see About BAE).

   ```sh
   git clone https://github.com/<your account>/BetterEffects
   cd BetterEffects
   git remote add upstream https://github.com/FELIXDAD/BetterEffects
   git fetch upstream --tags
   git switch -c my-bae v0.2.12
   ```

2. Read [AGENTS.md](../../AGENTS.md) first, then set up Rust as in [Building and running](../BUILDING.md).
3. Keep the changes small, one commit for each thing: that is what makes them easy to move to the next version.
4. Try it with a folder of its own, away from your settings and projects:

   ```sh
   BAE_HOME=/tmp/bae-try cargo run -p bae                      # Mac
   $env:BAE_HOME="D:\bae-try"; cargo run -p bae                # Windows, PowerShell
   ```

5. Package it with `cargo xtask dist`; the result is in `target/dist/`. Leave `--official` out: it is for whoever publishes BAE.

## Installing it, and going back

- **Install**: quit BAE. On Windows, unpack the zip into BAE's folder, over what is there; the plug-ins and scripts you added stay. On a Mac, drag `BAE.app` into Applications and replace the old one.
- **Back to the official version**: download it from the [releases page](https://github.com/FELIXDAD/BetterEffects/releases/latest) and install it the same way, or choose Use the Official One in BAE.
- Projects open in both.

## When a new version of BAE comes out

From 0.2.12 on, BAE knows that your copy was changed and does not replace it by itself. It asks:

- **Keep Mine**: not again for this version, but for the next one.
- **Use the Official One**: the new version is installed and your copy is kept as a whole, as “BAE 0.2.12 (changed)”: in BAE's folder on Windows, beside `BAE.app` on a Mac. A note in it says how to go back. BAE never deletes it.

On the command line, `bae update` only says so and replaces nothing; `bae update --official` does.

A copy counts as changed when its programs, shaders, or the plug-ins and presets that come with it are different. Licenses and notes do not count.

0.2.11 and earlier do not ask. If you changed one of those, first turn off Preferences → Updates → Check for new versions automatically.

## Moving your changes to the new version

```sh
git fetch upstream --tags
git rebase --onto v0.2.13 v0.2.12 my-bae      # the new version first, then the one you had
cargo xtask dist
```

Where there is a conflict, have the AI read what each side changed before it joins them; do not drop one side as a whole. Try the result before you install it.

## Giving it to everybody

Fixes are welcome, and so is anything that makes BAE behave more like After Effects. Read [CONTRIBUTING.md](../../CONTRIBUTING.md), branch from `dev`, and open the pull request against `dev`.

Features After Effects does not have are not taken in for now. As a plug-in everybody can use them at once; or keep them in your fork and tell us in [Ideas](https://github.com/FELIXDAD/BetterEffects/discussions/categories/ideas).
