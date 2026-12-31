# Plug-in market submission guide

Guide version 1.0 · 2026-12-30 · For BAE 0.2.11 and later · [中文](market.md)

This guide tells you how to submit a plug-in to the plug-in market of BAE. Do the steps in section 3 in sequence. Each step is one action. After it, the guide tells you what you see.

If you do not understand a step, or you do not see what the guide says, tell us its number in the [discussions](https://github.com/FELIXDAD/BetterEffects/discussions). We correct the guide.

| What you want to do | Go to |
|---|---|
| Submit a plug-in for the first time | Start at [section 1](#1-what-you-need), then complete [section 3](#3-steps) |
| Submit a font, a skin, an AE plug-in, an AE script or another kind | [0.1](#01-kinds-that-we-accept), then [3.4](#34-submit-method-a-the-form) |
| Add a panel to BAE, or replace one of its tools | [Section 8](#8-bae-extensions) |
| Let your AI (agent) do the work | [0.5](#05-let-an-ai-do-it). Copy the text there and give it to the agent |
| Find a rule | [Section 2](#2-rules) |
| Correct an error, or a failed review | [Section 7](#7-errors) |
| Release a new version, or remove a plug-in | [Section 5](#5-updates-and-removal) |
| Do a last check before you submit | [Appendix A](#appendix-a-checklist) |

## 0 Scope and words

### 0.1 Kinds that we accept

0.1.1 The kind of a plug-in sets its location in BAE. You must not set the location yourself.

0.1.2 You can submit these five kinds now, and people can install them.

| Kind | In the manifest | Location in BAE |
|---|---|---|
| Effect | `[[effect]]` | Effect ▸ 〈category〉 |
| Transition | `[[effect]]`, `category = "Transition"` | Effect ▸ Transition |
| Animation preset | `[[preset]]` | Effects & Presets ▸ Animation Presets ▸ 〈plug-in〉 |
| Project template | `[[template]]` | File ▸ New ▸ From Template |
| Script tool | `[[command]]` | Animation ▸ Script Tools |

0.1.3 You can register these kinds now. People cannot install them yet. We are working on them.

| Kind | What it is |
|---|---|
| Font | `.ttf` and `.otf` files, for BAE only |
| Skin | The colors of BAE's interface |
| AE plug-in | `.aex` and `.plugin` files |
| AE script | `.jsx` files, script panels included |
| AE extension panel | CEP extensions |
| BAE extension | A new panel, or a replacement for one of BAE's tools. See [section 8](#8-bae-extensions) |

0.1.4 You can also register LUTs, easing curves, workspaces, keyboard shortcuts, footage and more. See the [full table of kinds](market-kinds.md).

0.1.5 To register means to complete the form in 3.4. We record the plug-in. When a BAE version can install it, we tell you in the same place.

0.1.6 You must not write a kind into the manifest if you can only register it. BAE 0.2.11 does not know it and refuses the full plug-in.

### 0.2 Words with a fixed meaning

| Word | Meaning |
|---|---|
| must | If you do not do this, the plug-in cannot be listed. |
| must not | If you do this, the plug-in cannot be listed. |
| can | This is your decision. It has no effect on the listing. |
| we recommend | The plug-in can be listed without it, but it is less easy to use. |

There are three levels of notices. Each one is before the step that it is about:

- **Warning**: If you ignore it, people lose work, or their projects look different.
- **Caution**: If you ignore it, the step fails and you must do it again.
- **Note**: It helps you to understand. No action is necessary.

### 0.3 Glossary

| Word | Meaning |
|---|---|
| Plug-in | The thing that you made. One plug-in can contain more than one effect, preset, template or command. |
| Plug-in folder | The folder with all files of the plug-in. The manifest is at its top level. |
| Manifest | The file `bae-plugin.toml`. It tells BAE what the plug-in is. |
| Translation | The file `locales/zh-CN.toml`. It contains the Chinese names and descriptions. |
| Plug-in ID | The `id` in `[plugin]` of the manifest. Example: `com.example.soft-tint`. |
| Effect ID | The `id` in `[[effect]]` of the manifest. Example: `soft-tint`. |
| Version number | The `version` in the manifest. Example: `1.0.0`. |
| Package | The large file that `pack` makes. Its name ends with `.baeplugin`. People install this file. |
| Version file | The small file `bae-plugin.json` that `pack` makes. It contains the size and the fingerprint of the package. |
| Your repository | Your own public repository on GitHub. It contains the source files of the plug-in and its releases. |
| Release | One publication on GitHub. The package and the version file are in it. |
| Assets | The part of the release page with the files. |
| Tag | The name of a release. Example: `v1.0.0`. |
| Shader | A small program that calculates the picture. An effect is a shader in the language WGSL. |
| Fingerprint | A line of characters that is calculated from a file, also called sha256. If the file changes, it changes. |
| Register | To tell us with the form that the plug-in exists. See 0.1.5. |
| BAE repository | [`FELIXDAD/BetterEffects`](https://github.com/FELIXDAD/BetterEffects). |
| Entry | The file `market/entries/〈plug-in ID〉.json` in the BAE repository. The market lists the plug-in by it. |

### 0.4 Names in the examples

All examples use one plug-in, “Soft Tint”. When you do the steps, replace the names on the left with your own.

| In the examples | Replace it with |
|---|---|
| `soft-tint` | The name of your plug-in folder |
| `com.example.soft-tint` | Your plug-in ID |
| `example/soft-tint` | Your GitHub user name and the name of your repository |
| `1.0.0` | Your version number |

### 0.5 Let an AI do it

0.5.1 Your own AI can make the plug-in. This guide calls it the agent. BAE must be on its computer, see 1.1.

0.5.2 Copy all of this text and give it to the agent. First complete the first line.

```text
The effect that I want: (tell what the picture looks like, and which parameters there are)

Make an effect plug-in for BAE. Obey the plug-in market submission guide. First read this page from start to end:
https://raw.githubusercontent.com/FELIXDAD/BetterEffects/main/docs/plugins/market.en.md
Before you write the effect, also read these two pages (in Chinese):
https://raw.githubusercontent.com/FELIXDAD/BetterEffects/main/docs/plugins/wgsl.md
https://raw.githubusercontent.com/FELIXDAD/BetterEffects/main/docs/plugins/manifest.md
The samples are in samples.zip, see part 3.1. Start from soft-tint.

First ask me five things, and start only after my answer: the plug-in ID, the name, the license, the author, the address of the repository.
Then do parts 3.1 and 3.2. After each step, see what the guide says. If you do not see it, go to section 7.
In each command, write the full path of bae. For step 7 of 3.2, do not open a window. Make the two pictures as in 0.5.4 and look at them yourself.

Then stop and show me: the unchanged output of the check, the two pictures, and what each parameter does.
Without my agreement, do not make a repository, upload files, click Publish release or submit the form.
Make only one effect at a time.
```

0.5.3 The work is divided in this way.

| Work | Who does it |
|---|---|
| Write the effect and the translation, make the cover (3.1) | The agent |
| Check, pack, install, look at the picture, remove (3.2) | The agent |
| Select the plug-in ID, the name, the license, the author and the repository (steps 5 to 7 of 3.1) | You |
| Select the GitHub account and make the repository (step 1 of 3.3) | You |
| Click **Publish release** (step 6 of 3.3) | You, after you looked at it |
| Write the text for the form (3.4) | The agent, then you look at it |
| Submit the form (step 4 of 3.4) | You, after you looked at it |

0.5.4 The agent can see the picture without a window. First do step 6 of 3.2. Then download [look.py](https://raw.githubusercontent.com/FELIXDAD/BetterEffects/main/docs/plugins/look.py) and run it:

```sh
python3 look.py "/Applications/BAE.app/Contents/MacOS/bae" com.example.soft-tint/soft-tint pictures
```

Windows:

```powershell
python look.py "C:\BAE\bae.exe" com.example.soft-tint/soft-tint pictures
```

→ You see `before.png` and `after.png` in the folder `pictures`. The two pictures are different.

You can use `after.png` as the cover. Save it as `images/cover.png` and change `cover` in the manifest. Then do steps 4 and 5 of 3.2 again.

0.5.5 A plug-in from an agent must obey section 2 and section 6, the same as a plug-in from a person.

0.5.6 The agent must really do 3.2. The form must contain the unchanged output of `bae plugin check`.

0.5.7 Without BAE or without a graphics card, the agent cannot complete 3.2. You must not submit the plug-in then. Give the plug-in folder to a person who has BAE. This person does 3.2.

0.5.8 The name and the interface must not imitate a plug-in that costs money, or an effect of Adobe.

0.5.9 The agent must not copy the shader of somebody else. If a license lets you share it, you can use it, but you must name the source and the license as in 2.8.5.

0.5.10 Complete one plug-in before you submit the next one. You must not submit many plug-ins that nobody looked at.

## 1 What you need

1.1 BAE 0.2.11 or later. [Download it](https://github.com/FELIXDAD/BetterEffects/releases/latest).

1.2 A GitHub account. [Make one, it is free](https://github.com/signup).

1.3 A plug-in. If you have none, start with a sample from [appendix B](#appendix-b-samples).

1.4 A cover picture. Make it with your plug-in.

1.5 A license. It must let other people use and share your plug-in.

1.6 You do not need to know git. You do not need other software.

## 2 Rules

The numbers do not change. Check results and reviews refer to them.

### 2.1 Plug-in, folder, repository

2.1.1 Each plug-in must have its own folder. The manifest must be at the top level.

2.1.2 Each repository must contain only one plug-in.

2.1.3 The repository must be public. The source files of the plug-in must be in it.

2.1.4 One plug-in can contain more than one kind. The market lists it as one kind only, in this order: script tool, effect, project template, animation preset.

2.1.5 The plug-in must work immediately after the installation. It must not ask for a registration, a payment or another download. 2.13.3 is the exception.

### 2.2 Manifest

2.2.1 The manifest must contain all of these keys.

| Section | Key | What to write |
|---|---|---|
| Top | `schema_version` | Always `1` |
| `[plugin]` | `id` | The plug-in ID, see 2.3 |
| `[plugin]` | `version` | The version number, see 2.9 |
| `[plugin]` | `api` | Always `"1.0"` |
| `[plugin]` | `name` | The English name, see 2.4 |
| `[plugin]` | `description` | One English sentence for the list |
| `[plugin]` | `authors` | The author. The name is public |
| `[plugin]` | `license` | The short name of the license, see 2.8 |
| `[market]` | `category` | The category in the market, see 2.5 |
| `[market]` | `cover` | The location of the cover, see 2.7 |
| `[market]` | `repository` | The address of your repository. It starts with `https://` |

2.2.2 `[market]` can also contain these keys.

| Key | What to write |
|---|---|
| `about` | A few sentences: what the plug-in does and how to use it |
| `changes` | What is new in this version |
| `tags` | More words for the search |
| `screenshots` | More pictures. The rules are the same as for the cover |

2.2.3 The manifest must not contain a key with a spelling error. If BAE finds an unknown key, it refuses the full plug-in.

2.2.4 For all keys, see the [manifest reference](manifest.md) (Chinese).

### 2.3 IDs

2.3.1 The plug-in ID must be a domain name in reverse, with two parts or more. Example: `com.example.soft-tint`. If you have no domain, use `io.github.〈user name〉.〈plug-in name〉`, or the shorter `〈user name〉.〈plug-in name〉`.

2.3.2 An ID must contain only lowercase English letters, digits and `-`. Put `.` between the parts.

2.3.3 A plug-in ID must not start with `bae.` or `org.bae.`. These are for BAE's own plug-ins.

2.3.4 After the release, an ID must not change. The projects of your users contain the ID. To change the name, change only `name`.

2.3.5 The first 31 bytes of “plug-in ID/effect ID” must be unique. They must not be the same as those of your other effects, or of an effect in the market.

**Note**: An `.aep` file keeps 31 bytes of the internal name of an effect. The remaining bytes are lost. If two effects have the same first 31 bytes, the `.aep` file cannot tell them apart.

2.3.6 We recommend that “plug-in ID/effect ID” has 31 bytes or less. One English letter, digit or symbol is one byte. If it is longer, first remove `io.github.`, then make the effect ID shorter. Example: `example.edge-dim/dim`.

| | Plug-in ID/effect ID | What stays in the `.aep` file |
|---|---|---|
| Correct | `com.example.soft-tint/soft-tint` (31 bytes) | All of it |
| Incorrect | `com.example.film-looks/film-grain-soft` | `com.example.film-looks/film-gra` |
| Incorrect | `com.example.film-looks/film-grain-hard` | `com.example.film-looks/film-gra` |

The two incorrect effects are the same in the `.aep` file. To correct this, make the effect IDs shorter, for example `soft-grain` and `hard-grain`.

2.3.7 The `id` of each parameter must be a unique number. If you remove a parameter, you must not use its `id` again.

2.3.8 The `id` of a parameter must not be more than `9999999`. This is a maximum of 7 digits.

**Note**: If the number is longer, the parameter goes back to its default value when an `.aep` file is opened again.

### 2.4 Names and texts

2.4.1 The names and descriptions in the manifest must be in English. The English interface shows them.

2.4.2 We recommend that the translation contains Chinese names and descriptions. The Chinese interface shows them. If there are none, we can add them.

2.4.3 The name must not be the same as the name of another plug-in in the market. Uppercase and lowercase letters count as the same.

2.4.4 The name must not be, or contain, the name of a product of somebody else. Examples: Adobe, After Effects, Sapphire, Trapcode, Deep Glow.

2.4.5 The description must agree with what the plug-in does.

2.4.6 We recommend a maximum of 70 letters for `description`.

The market shows the text of the manifest in this way:

<img src="images/card.en.webp" width="720" alt="A card in the market. From top to bottom: the cover is cover in [market], the name is name in [plugin], then description and authors. BAE writes the location itself">

### 2.5 Categories

2.5.1 The `category` in `[market]` is the category in the market. It must be one of these words.

| Write | Meaning | Write | Meaning |
|---|---|---|---|
| `stylize` | Stylize | `text` | Text |
| `blur-sharpen` | Blur & Sharpen | `motion` | Animation presets |
| `color` | Color Correction | `template` | Project templates |
| `distort` | Distort | `workflow` | Script tools |
| `generate` | Generate | `other` | Other |
| `transition` | Transition | | |

2.5.2 The [full table of kinds](market-kinds.md) has more categories. Write one of them into the form in 3.4. You must not write it into the manifest.

2.5.3 The `category` in `[[effect]]` is the group in the Effect menu. It must be one of these.

| Write | Write | Write |
|---|---|---|
| `3D Channel` | `Generate` | `Stylize` |
| `Audio` | `Immersive Video` | `Text` |
| `Blur & Sharpen` | `Keying` | `Time` |
| `Channel` | `Matte` | `Transition` |
| `Color Correction` | `Noise & Grain` | `Utility` |
| `Distort` | `Perspective` | |
| `Expression Controls` | `Simulation` | |

### 2.6 Files

2.6.1 A package must contain only these files. If there is another file, `pack` refuses the plug-in.

| Use | Ending |
|---|---|
| BAE reads it | `.toml` `.json` `.wgsl` `.js` `.mjs` `.jsx` |
| BAE uses it as it is | `.baepreset` `.ffx` `.bae` `.baez` `.cube` `.3dl` |
| People look at it | `.png` `.jpg` `.jpeg` `.webp` `.svg` `.md` `.txt` |
| No ending | `LICENSE` `COPYING` `NOTICE` `README` `AUTHORS` `CHANGELOG` |

**Note**: BAE ignores files whose names start with `.`, and `Thumbs.db`. They are not an error.

2.6.2 The package must not be larger than 64 MB.

2.6.3 A file name must not contain `< > " | ? * :` or `\`. It must not end with `.` or a space.

2.6.4 In one folder, two file names must not differ only in uppercase and lowercase letters.

2.6.5 The files must not contain user names, paths or passwords from your computer.

### 2.7 Cover and screenshots

2.7.1 Each plug-in must have one cover.

2.7.2 The picture must be a PNG, JPG or WebP file. Each picture must not be larger than 400 KB.

2.7.3 We recommend 640 × 360 for the cover.

2.7.4 The cover must show a picture that was made with this plug-in.

2.7.5 The pictures must not contain logos, footage or people that you have no right to use.

### 2.8 License

2.8.1 The full text of the license must be at the top level of the plug-in folder. The file name must be `LICENSE`. It can have an ending, for example `LICENSE.txt`.

2.8.2 `license` must be the SPDX short name of the license. It must agree with the full text.

2.8.3 You can use these licenses immediately:

`MIT` `MIT-0` `Apache-2.0` `BSD-2-Clause` `BSD-3-Clause` `0BSD` `ISC` `Zlib` `Unlicense` `CC0-1.0` `CC-BY-4.0` `CC-BY-SA-4.0` `MPL-2.0` `LGPL-3.0-only` `LGPL-3.0-or-later` `GPL-3.0-only` `GPL-3.0-or-later`

2.8.4 For another license, a person decides. It must let everybody use and share the plug-in.

2.8.5 If the plug-in contains work of other people, you must name them and their license. Write this into `NOTICE` or `README.md`.

**Note**: If you do not know which license to select, select `MIT`. It is the shortest and gives the most freedom.

### 2.9 Version number

2.9.1 The version number must have three numbers with `.` between them. Example: `1.0.0`.

2.9.2 The tag of the release must be `v` and the version number. Example: `v1.0.0`.

**Warning**: If the picture changes and you increase only the last two numbers, the old projects of your users change without a question.

2.9.3 If the same parameters give a different picture, you must increase the first number. Example: `1.4.2` becomes `2.0.0`.

2.9.4 If the picture does not change, you must increase only the last two numbers. Example: `1.4.2` becomes `1.4.3`.

2.9.5 If the version number starts with `0.`, the second number replaces the first one. If the picture changes, `0.3.1` becomes `0.4.0`.

**Note**: BAE installs a new version automatically if the picture stays the same. If the picture changes, BAE asks the user first.

2.9.6 After the release, the files of a version must not change. To change something, release a new version number.

### 2.10 Effects

2.10.1 An effect must be a WGSL shader. See the [WGSL reference](wgsl.md) (Chinese).

2.10.2 Each loop in the shader must have a fixed limit. Example: `for (var i = 0; i < min(n, 64); i++)`.

2.10.3 The effect must work on Windows and on the Mac. We do a check on the two systems.

2.10.4 We recommend default values that make a visible change immediately.

### 2.11 Animation presets and project templates

2.11.1 A preset must be a `.baepreset` or `.ffx` file.

2.11.2 If a preset uses an effect of another plug-in, that plug-in must be in `[dependencies]` of the manifest.

2.11.3 A template must be a `.baez` or `.bae` file. If it contains footage, it must be a `.baez` file.

**Warning**: A project from Save As contains its edit history, the names of its authors and the footage that you deleted.

2.11.4 You must make the template with File ▸ Dependencies ▸ Package Project...

2.11.5 You must have the right to share all pictures, movies, sounds and fonts in the template.

2.11.6 Presets and templates must not be the work of Adobe or other people. The exception is a license that lets you share them.

### 2.12 Script tools

2.12.1 A script must be source code that people can read. It must not be minified or obfuscated, and must not be a `.jsxbin` file.

2.12.2 `[permissions]` must contain all that the script does. BAE stops the script if it does something else.

2.12.3 `[permissions]` must not contain permissions that the script does not use.

2.12.4 If the script connects to the internet, each address must be in the manifest. The description must tell what the script sends, and why.

2.12.5 Each command must have a `schema` file. If the command has no parameters, copy the file from the sample.

2.12.6 Each command must have the line `menu = "Animation/Script Tools"`. Without this line, the command is not in the menu.

2.12.7 The installation runs nothing. The plug-in must not ask the user to run an installation script.

### 2.13 Plug-ins without visible source code

These rules are for `.aex`, `.plugin`, `.jsxbin` and minified CEP extensions. At this time, you can only register them.

2.13.1 The author must register the plug-in, or its license must let other people share it.

2.13.2 The author must show that they are the author. Use the repository or the website of the author for this.

2.13.3 You can register a plug-in that costs money or needs a login. The market shows only a button to its website. The files do not go through us.

2.13.4 You must not register a cracked or modified plug-in, or one that goes around a license.

2.13.5 You must tell which systems it supports: Windows, Mac or the two.

2.13.6 A person releases each version. The market does not take new versions automatically and does not update them automatically.

**Note**: Before the installation, the user sees the author, and that the plug-in contains a program that we cannot read. The user must agree first. Plug-ins with public source code come first and get a label.

## 3 Steps

If you can only register your kind, go to 3.4.

For the other kinds there are five parts. Do only one of 3.4 and 3.5:

- 3.4: Complete a form. You do not need git. **We recommend this method.**
- 3.5: Make a pull request yourself. Use this method if you know git.

### 3.1 Make the plug-in folder

If you have a plug-in folder, start at step 4.

1. Download [samples.zip](https://github.com/FELIXDAD/BetterEffects/raw/main/docs/plugins/samples.zip).
   → You see one file, `samples.zip`.
2. Unzip it.
   → You see four folders: `soft-tint` (effect), `soft-start` (animation preset), `plain-title` (project template) and `number-layers` (script tool).
3. Copy the folder that you need into a new, empty folder.
   → You see only this one plug-in folder in it.
4. Open `bae-plugin.toml` from the plug-in folder in a text editor.
   → You see `schema_version = 1` on the first line.

**Warning**: After the release, the plug-in ID and the effect IDs must not change. If they change, old projects do not find your effect.

5. Change `id` to your plug-in ID. Obey 2.3.
6. Change `name`, `description`, `authors` and `license`. Obey 2.4 and 2.8.
7. Change `category`, `about` and `repository` in `[market]`. Obey 2.2 and 2.5.
8. Put your effect, preset, template or script into the plug-in folder. Replace the one from the sample.
   - An effect or a script is code. If you do not write code, let an AI do it, see 0.5.
   - A preset or a template needs no code. Make it in BAE and save it, see appendix B.2 and B.3.
9. Change the section `[[effect]]`, `[[preset]]`, `[[template]]` or `[[command]]`. Write your own file and name into it.
10. Save the manifest.
    → A search for `com.example`, `Example Studio` and `github.com/example/` finds nothing in the manifest.
11. Save your cover as `images/cover.jpg`. Replace the picture from the sample.
    - If you have no cover yet, keep the picture from the sample. After step 7 of 3.2 you have a picture. Then replace the cover, and start again at step 4 of 3.2.
12. Save the full text of the license as `LICENSE`. For MIT, change only the year and the name.
    → You see your name in `LICENSE`, and not `Example Studio`.
13. Open `locales/zh-CN.toml`. Write the Chinese names, or delete the file if you do not know Chinese.
    → You see these files in the plug-in folder:

```text
soft-tint/
  bae-plugin.toml          the manifest
  LICENSE                  the full text of the license
  images/cover.jpg         the cover
  locales/zh-CN.toml       the translation
  shaders/soft_tint.wgsl   your content (here the shader of the effect)
```

### 3.2 Check and pack

1. Open a terminal in the folder that contains the plug-in folder.
   - Mac: Open Terminal. Type `cd` and a space, drag the folder into the window, and press Return.
   - Windows: Open the folder in File Explorer. Type `powershell` into the address bar, and press Enter.

   → You see a window for commands.

2. Copy the line below, paste it, and press Return. After this, the word `bae` works.

   Mac:

   ```sh
   bae() { /Applications/BAE.app/Contents/MacOS/bae "$@"; }
   ```

   Windows (replace the path with the folder where you unzipped BAE):

   ```powershell
   function bae { [Console]::OutputEncoding = [Text.Encoding]::UTF8; & "C:\BAE\bae.exe" @args | Out-Host }
   ```

   → You see no error.

   **Caution**: This line works only until you close the window. In a new window, do this step again.

3. Look at the version of BAE.

   ```sh
   bae --version
   ```

   → You see `bae 0.2.11` or a higher number.

4. Check the plug-in folder.

   ```sh
   bae plugin check soft-tint
   ```

   → You see `ok` and nothing below it:

   ```text
   soft-tint: ok — com.example.soft-tint 1.0.0 (API 1.0), effects: com.example.soft-tint/soft-tint
   ```

   → If you see `failed` or “This is to be mended”, go to [section 7](#7-errors). Correct the error, then do this step again.

5. Pack it.

   ```sh
   bae plugin pack soft-tint
   ```

   → You see the names of two new files:

   ```text
   ./com.example.soft-tint-1.0.0.baeplugin
     size   34392
     sha256 e8a03675d4a0ff8e50b7fb26cf1e553be05b11f6a1798b2bfeca9ac4e434e357
   ./bae-plugin.json
   Put both files into the release: people install from the repository by the small one.
   ```

   **Note**: The numbers after `size` and `sha256` are different for each plug-in.

   **Caution**: You must not change the names or the contents of these two files.

6. Install your package to try it.

   ```sh
   bae plugin install com.example.soft-tint-1.0.0.baeplugin
   ```

   → You see:

   ```text
   Soft Tint 1.0.0 is installed.
   BAE loads it when it starts. One that is open finds it with Preferences > Plug-in & Script Folders > Search Again.
   ```

   → If the plug-in contains a script, you first see what it can do, and a line with `--approve`. Copy this line, paste it, and press Return.

7. Open BAE. Find your plug-in at the location in 0.1.2, and use it one time.
   → You see the same result as on your cover.

8. Remove the plug-in.

   ```sh
   bae plugin remove com.example.soft-tint
   ```

   → You see: `Soft Tint is removed. Projects that use it keep what they have of it.`

   **Note**: If you do not remove it, BAE refuses the installation from GitHub or the market later. See E22.

### 3.3 Release it in your repository

1. [Make a new repository](https://github.com/new) on GitHub. For **Repository name**, use the name from step 7 of 3.1. Select **Public**. Click **Create repository** at the bottom.
   → You see the page of the new repository.
2. In the box **Quick setup** at the top of the page, click **uploading an existing file**. Drag all files from **inside** the plug-in folder into the page. Click **Commit changes**.
   → You see `bae-plugin.toml` at the top level of the repository.
3. Click **Releases** on the right side of the page. Click **Create a new release**.
   → You see the form for a release.
4. Click **Choose a tag**. Type `v1.0.0`. Click **Create new tag**.
   → You see `v1.0.0` as the tag.

   **Caution**: The number in the tag must be the same as `version` in the manifest. See 2.9.2.

5. Drag the **two files** from `pack` into the box **Attach binaries**.
   → You see two lines: `com.example.soft-tint-1.0.0.baeplugin` and `bae-plugin.json`.

   **Warning**: After the release, you must not replace these two files. If you do, the installation fails for your users.

6. Click **Publish release**.
   → You see the two files below **Assets**.
7. Install the plug-in from your repository. Replace `example/soft-tint` with your user name and the name of your repository.

   ```sh
   bae plugin install example/soft-tint
   ```

   → You see `Soft Tint 1.0.0 is installed.`
8. Remove it again. Use the command of step 8 in 3.2.

Steps 4 to 6 look like this (an illustration, not a screenshot):

<img src="images/release-files.webp" width="720" alt="Illustration: the tag is v1.0.0; the two files com.example.soft-tint-1.0.0.baeplugin and bae-plugin.json are attached; then Publish release">

**Note**: People can now install the plug-in with the address of your repository. To let them find it in the market, continue with 3.4 or 3.5.

### 3.4 Submit, method A: the form

1. Open [Submit a plug-in](https://github.com/FELIXDAD/BetterEffects/issues/new?template=submit-plugin.yml).
   → You see a form with the title “提交插件 / Submit a plug-in”.
2. Complete the form from top to bottom: kind, category, address of the repository, version number, license, source code.
   - Find the category in the [full table of kinds](market-kinds.md), and write its ID.
   - For the version number, write the tag of the release, for example `v1.0.0`.
   - If you can only register your kind and have no package, write the address of its web page. Leave the version number empty.
3. Read each line with a checkbox. If it is correct, select it.
4. Click **Create** at the bottom.
   → You see a new issue with your text.
5. Wait for our answer. We write the entry. No other action is necessary.

The first half of the form looks like this:

<img src="images/form.webp" width="720" alt="The form to submit a plug-in: kind, category, address of the repository, version number, license, source code">

### 3.5 Submit, method B: a pull request

If you did 3.4, do not do this part. If you can only register your kind, do not do this part.

1. Open the [BAE repository](https://github.com/FELIXDAD/BetterEffects). Click **Fork**. Clear **Copy the `main` branch only**. Click **Create fork**.
   → You see `BetterEffects` below your user name.
2. Get your fork. Take only the folder `market`.

   ```sh
   git clone --branch dev --depth 1 --filter=blob:none --sparse https://github.com/example/BetterEffects
   cd BetterEffects
   git sparse-checkout set market
   ```

   → You see the folder `market/entries`.
3. Make a new branch.

   ```sh
   git switch -c market/com.example.soft-tint
   ```

4. Write the entry. The first part is the package on your computer. The second part is its download address in the release.

   ```sh
   bae plugin release-entry ../com.example.soft-tint-1.0.0.baeplugin --url https://github.com/example/soft-tint/releases/download/v1.0.0/com.example.soft-tint-1.0.0.baeplugin
   ```

   → You see: `Soft Tint 1.0.0 is listed in market/entries/com.example.soft-tint.json`
5. Commit the two locations and push them.

   ```sh
   git add market/entries/com.example.soft-tint.json market/pictures
   git commit -m "market: add Soft Tint"
   git push -u origin market/com.example.soft-tint
   ```

   **Caution**: You must not change other files.
6. Make a pull request to `dev`. Use this address, and replace `example` with your user name:

   ```text
   https://github.com/FELIXDAD/BetterEffects/compare/dev...example:BetterEffects:market/com.example.soft-tint?expand=1&template=market.md
   ```

   → You see a checklist in the text of the pull request.
7. Complete the checklist. Click **Create pull request**.
   → You see the new pull request. The check results appear below it.

**Note**: The market takes later versions from your repository automatically. If you do not want this, add `--no-follow` to the command in step 4.

## 4 Review

### 4.1 What the machine checks

4.1.1 The entry: Is it complete? Is the name unique?

4.1.2 The package: Do its size, fingerprint and license agree with the entry?

4.1.3 The installation: We install and remove it one time on Windows and one time on the Mac.

4.1.4 The picture: We draw one frame of each effect, put each preset on a layer, and open each template one time.

### 4.2 What a person checks

4.2.1 Effects, presets and templates: Do the text and the pictures agree with what the plug-in does?

4.2.2 Script tools: We read all of the source code. We record the version that we read.

4.2.3 If you use the form, a person looks at the plug-in first. Before this, we run nothing that is in it.

### 4.3 Results

| Result | Meaning | What you do |
|---|---|---|
| Accepted | The plug-in is listed. | No action is necessary. |
| Changes necessary | It does not obey some rules. The answer contains the numbers. | Correct it, release a new version, and answer in the same place. |
| Registered | We recorded it. No BAE version can install it yet. | Wait. We tell you in the same place. |
| Refused | It is in [section 6](#6-what-we-do-not-accept). The answer contains the number. | People can still install it from your repository. |

4.3.1 Each submission gets an answer. We do not promise a number of days.

4.3.2 After we accept a plug-in, we sign and publish the list of the market. When users open the market the next time, they see your plug-in.

## 5 Updates and removal

### 5.1 Release a new version

1. Change `version`. Obey 2.9.
2. Change `changes`. Write what is new in this version.
3. Do 3.2.
4. Upload the changed source files to your repository.
5. Do steps 3 to 6 of 3.3. Use the new version number for the tag.
   → You do not submit it again. The market looks at your repository one time each hour.

**Note**: If the version before is installed on your computer, `bae plugin check` compares the two. If an effect changed and you increased only the last numbers, you see E10.

### 5.2 When a person must look

5.2.1 The market takes a new version automatically if all of these are correct:

- The version number is higher.
- The plug-in ID, the name, the category and the license are the same.
- There are no additional permissions.
- There is no script.
- All checks in 4.1 are successful.

5.2.2 A person must look at a version with a script, with more permissions, or with a new name, category or license. You do not submit it again.

5.2.3 With a new plug-in ID, it is another plug-in. Start again at 3.4.

5.2.4 If the same version fails three times, the market stops. Correct it, then release a higher version number.

### 5.3 Removal

5.3.1 To remove your plug-in, open an [issue](https://github.com/FELIXDAD/BetterEffects/issues/new). Write the plug-in ID and the reason.

5.3.2 After the removal, nobody can install it from the market. It continues to work for people who have it.

5.3.3 If a plug-in causes harm, we remove it immediately and disable it in BAE. The users see the reason.

## 6 What we do not accept

6.1 Native plug-ins for BAE itself: `.dll`, `.dylib`, `.so`.

6.2 Programs and unreadable scripts in a package: `.exe`, `.jsxbin`, minified or obfuscated code. Register `.aex` and `.plugin` files as in 2.13.

6.3 Cracked plug-ins, or parts of plug-ins that cost money.

6.4 Icons, footage, fonts, presets and templates of Adobe or other people. The exception is a license that lets you share them.

6.5 Plug-ins without a license, or with a license that does not let people share them. 2.13.3 is the exception.

6.6 Plug-ins whose name or look makes people think of the product of somebody else.

6.7 Plug-ins that collect or send information secretly.

6.8 Plug-ins that ask the user to run an installation script.

## 7 Errors

On the left is what BAE or the check says. On the right is the correction. `…` is your own name.

### 7.1 Check and pack

| No. | You see | What you do |
|---|---|---|
| E1 | `cannot read the manifest`, or “there is no bae-plugin.toml in it” | Write the name of the plug-in folder after the command. The manifest must be at its top level (2.1.1). |
| E2 | `unknown field …, expected one of …` | The key is incorrect. Use one from the list (2.2.3). The two numbers are the line and the column. |
| E3 | `missing field …` | Add this key. |
| E4 | `file … does not exist in the package` | Add the file, or correct its location in the manifest. If the manifest names a cover, the picture must be there. |
| E5 | `plugin id segment … must match …` | Use only lowercase letters, digits and `-` (2.3.2). |
| E6 | `invalid version …` | Write three numbers, for example `1.0.0` (2.9.1). |
| E7 | `[market]: unknown category …` | Use a word from 2.5.1. |
| E8 | “The Effect menu has no such category, or none is given” | Use a word from 2.5.3. |
| E9 | `effect "…": …` after a `.wgsl` file and a line number | There is an error in the shader. Correct this line (2.10.1). |
| E10 | “the shader or the parameters of … changed, or it is gone, but the version only went up a little” | Draw the same frame with the two versions. If the picture is the same, change nothing. If not, use the version number in the message (2.9.3). |
| E11 | `this loop has no limit that can be worked out` | Give the loop a fixed limit (2.10.2). |
| E12 | “The English name is a Chinese one” | Write the English name into the manifest and the Chinese one into the translation (2.4.1). |
| E13 | “There is no Chinese name” | This is only a reminder. Add it to the translation if you can (2.4.2). |
| E14 | “The market still needs `license`, `description`, `authors`, `cover`” | Add the keys in the message (2.2.1). |
| E15 | “These presets use an effect of another plug-in” | Write this plug-in into `[dependencies]` (2.11.2). |
| E16 | “The menu given for … does not matter any more” | This is only a reminder. Change `menu` to `"Animation/Script Tools"` (2.12.6). |
| E17 | “… in it is a kind of file no plug-in may have” | Remove the file from the plug-in folder (2.6.1). |
| E18 | “not every system can have a file named …” | Change the file name (2.6.3). |
| E19 | `it is for a newer BAE than …` | Write `"1.0"` for `api` (2.2.1), or update BAE. |
| E26 | `param "…": default … is outside range […]` | Change `default` or `range`. The default value must be in the range. |

### 7.2 Install and release

| No. | You see | What you do |
|---|---|---|
| E20 | “GitHub has no … that everybody can see” | Examine the name. Make sure that the repository is public (2.1.3). |
| E21 | “the release is called …, the plug-in in it says it is …” | The tag and `version` must agree (2.9.2). Release a new version. |
| E22 | “… is installed already, from …. Remove that one first” | Run `bae plugin remove 〈plug-in ID〉`, then install it again. |
| E23 | “the package is not what its release says it is” | The two files are from different packs. Pack again and release a new version (2.9.6). |
| E24 | “Nothing was released in … yet” | The repository has no release. Do 3.3. |
| E25 | “It carries a script, which could: …” | This is not an error. Read it, then run the command with `--approve`. |

### 7.3 Entry and pull request

| No. | You see | What you do |
|---|---|---|
| E30 | “the package still needs: LICENSE” | Put the full text of the license into the plug-in folder (2.8.1). |
| E31 | “the package still needs: [market]” | Add the section `[market]` to the manifest (2.2.1). |
| E32 | “the package still needs: … with at most 400 KB” | Make the picture smaller than 400 KB (2.7.2). |
| E33 | “the package still needs: an address that begins with https://” | For `--url`, use the download address of the file in the release. |
| E34 | `` `repository`: where its source is …`` | Write `repository` into the manifest (2.2.1). |
| E35 | `… is called “…”, too` | A plug-in in the market has the same name. Use another name (2.4.3). |
| E36 | `the name is, or contains, that of somebody else's product` | Use another name (2.4.4). |
| E37 | `… is published and cannot become another file` | Release a new version. Do not replace the old one (2.9.6). |
| E38 | `packages are kept in a release on GitHub` | Put the package into a release of your repository (3.3). |
| E39 | `with its first values it changes nothing one could see` | Use default values that make a visible change (2.10.4). |

If you change something in the package, pack it again, use a new version number, and release it again.

## 8 BAE extensions

A BAE extension adds a function to BAE itself. There are two kinds:

| Kind | What it does | Example |
|---|---|---|
| New panel | Adds a panel to Window ▸ Extensions | A node graph editor |
| Replacement tool | Replaces one of BAE's own tools | A pen that draws B-splines |

8.1 At this time, you can only register BAE extensions. When a BAE version can install them, we list them.

8.2 The manifest and the interface are not decided yet. Do not make a package from a guess.

8.3 You can register one now. Do 3.4 and select “BAE 扩展：加面板 / BAE extension: new panel” or “BAE 扩展：换工具 / BAE extension: replacement tool”.

8.4 You must tell us which functions it needs. Select them from this list:

| Function | Meaning |
|---|---|
| Read | The composition, the selected layers and effects, the parameters, the keyframes and the time |
| Change | Run the commands of BAE. The user can undo each change |
| See | Get one frame of a layer or an effect |
| Make an effect | Give BAE a shader and a list of parameters, and get a real effect |
| Store | Keep the data of the extension in the project |

8.5 For a replacement tool, you must tell us which tool it replaces, and as what it stores the result. At this time, only one is open: the pen, for mask paths.

8.6 Section 6 also applies to extensions. We do not accept native code.

## Appendix A Checklist

- [ ] `bae plugin check` says only `ok` (3.2).
- [ ] I installed the plug-in and used it one time (3.2).
- [ ] The IDs are final, and their first 31 bytes are unique (2.3).
- [ ] `repository` is my public repository (2.2.1).
- [ ] There is a `LICENSE` file, and it agrees with the manifest (2.8).
- [ ] The cover was made with this plug-in and is not larger than 400 KB (2.7).
- [ ] I made all parts myself, or their license lets me share them (2.8.5).
- [ ] The pictures and files do not contain my user name or my paths (2.6.5).
- [ ] The tag of the release is `v` and the version number (2.9.2).
- [ ] The two files are in the release (3.3).
- [ ] The plug-in installs from my repository (3.3).

## Appendix B Samples

All four samples are in [samples.zip](https://github.com/FELIXDAD/BetterEffects/raw/main/docs/plugins/samples.zip). You can also [see them on GitHub](samples). We checked, packed and installed them with BAE 0.2.11.

Each sample has a `LICENSE`, an `images/cover.jpg` and a `locales/zh-CN.toml`. Below are only the other parts.

### B.1 Effect: `soft-tint`

`bae-plugin.toml`:

```toml
schema_version = 1

[plugin]
id = "com.example.soft-tint"
version = "1.0.0"
api = "1.0"
name = "Soft Tint"
description = "Tints the picture with one color."
authors = ["Example Studio"]
license = "MIT"

[market]
category = "color"
tags = ["tint", "color", "mood"]
cover = "images/cover.jpg"
about = "Mixes one color into the picture and keeps light and dark as they are."
changes = "First version."
repository = "https://github.com/example/soft-tint"

[[effect]]
id = "soft-tint"
name = "Soft Tint"
category = "Color Correction"
implementation = "wgsl"
shader = "shaders/soft_tint.wgsl"

[[effect.param]]
id = 1
key = "tint"
type = "color"
name = "Tint Color"
default = [1.0, 0.45, 0.2]

[[effect.param]]
id = 2
key = "amount"
type = "float"
name = "Amount"
default = 60.0
range = [0.0, 100.0]
display = "percent"
```

`shaders/soft_tint.wgsl`:

```wgsl
fn soft_tint(c: vec4<f32>, px: BaePixel) -> vec4<f32> {
    let s = bae_unpremultiply(c);
    let light = dot(s.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    let tinted = mix(s.rgb, params.tint.rgb * light * 1.6, params.amount / 100.0);
    return bae_premultiply(vec4<f32>(tinted, s.a));
}
```

`locales/zh-CN.toml`:

```toml
[plugin]
name = "柔和染色"
description = "给画面染上一种颜色。"

[effect.soft-tint]
name = "柔和染色"

[effect.soft-tint.params]
tint = "染色颜色"
amount = "数量"

[market]
about = "把一种颜色混进画面，亮的还是亮，暗的还是暗。"
changes = "第一版。"
tags = ["染色", "调色", "氛围"]
```

### B.2 Animation preset: `soft-start`

Write `[plugin]` and `[market]` as in B.1, with `"motion"` for `category`. Replace the `[[effect]]` sections with:

```toml
[[preset]]
id = "soft-start"
name = "Soft Start"
file = "presets/soft-start.baepreset"
description = "The layer fades in from where it begins."
```

You make `presets/soft-start.baepreset` in BAE: Select the finished layer, then use Animation ▸ Save Animation Preset...

### B.3 Project template: `plain-title`

Use `"template"` for `category`. Replace the `[[effect]]` sections with:

```toml
[[template]]
id = "plain-title"
name = "Plain Title"
file = "templates/plain-title.baez"
description = "One title, 1920 x 1080, 25 fps."
```

You make `templates/plain-title.baez` with File ▸ Dependencies ▸ Package Project... (2.11.4).

### B.4 Script tool: `number-layers`

Use `"workflow"` for `category`. Replace the `[[effect]]` sections with:

```toml
[script]
entry = "scripts/main.js"

[permissions]
project = "write"

[[command]]
id = "number"
name = "Number Layers"
implementation = "script"
entry = "number"
schema = "schemas/number.json"
menu = "Animation/Script Tools"
description = "Names the selected layers 1, 2, 3 from top to bottom."
```

`scripts/main.js`:

```js
import { app, CompItem } from "bae";

export function number() {
  const comp = app.project.activeItem;
  if (!(comp instanceof CompItem)) throw new Error("Open a composition first.");
  const layers = [...comp.selectedLayers].sort((a, b) => a.index - b.index);
  if (!layers.length) throw new Error("Select a layer first.");
  layers.forEach((layer, n) => { layer.name = String(n + 1); });
  return { named: layers.length };
}
```

If the command has no parameters, `schemas/number.json` is:

```json
{
  "type": "object",
  "properties": {},
  "additionalProperties": false
}
```

## Appendix C Changes to this guide

| Guide version | Date | What changed |
|---|---|---|
| 1.0 | 2026-12-30 | First version. You can submit effects, transitions, animation presets, project templates and script tools. You can register the other kinds. |
