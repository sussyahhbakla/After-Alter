# vendor/vello：为什么有这份拷贝

这里是 crates.io 上的 vello 0.12.0，通过根 `Cargo.toml` 的 `[patch.crates-io]` 替换掉注册表里的 vello。许可证（MIT 或 Apache-2.0）见同目录的 `LICENSE-MIT` 和 `LICENSE-APACHE`。拷了 `src/`、`Cargo.toml`、`Cargo.toml.orig`、`README.md` 和两份许可证，都是原样。

## 改了什么

只改了 `src/shaders.rs` 的一行（有 `BAE patch` 注释）：`vello_shaders::SHADERS` 换成 `vello_shaders::shaders()`。

## 为什么

`vendor/vello_shaders` 把着色器文本压缩后放进可执行文件，第一次用时解开，所以不能再是常量（见那边 `BAE-PATCH.md` 的第 6 处）。vello 按值取常量里的文本，不改它就只能把 155 KB 文本原样放进程序。

## 以后升级 Vello 怎么办

把新版本从 `~/.cargo/registry/src/*/vello-<版本>` 拷过来替换本目录（同样的文件），改同一行，保留本文件；`vendor/vello_shaders` 要一起换到对应的版本。跑 `cargo test -p bae-vector`：任何一段文本取错了，建管线就会失败。
