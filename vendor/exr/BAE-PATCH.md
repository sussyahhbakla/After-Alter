# vendor/exr：为什么有这份拷贝

这里是 crates.io 上的 exr 1.74.3，通过根 `Cargo.toml` 的 `[patch.crates-io]` 替换掉注册表里的那份。许可证（BSD-3-Clause）见同目录的 `LICENSE.md`。拷了 `src/`、`Cargo.toml`、`Cargo.toml.orig`、`LICENSE.md`、`README.md`；`Cargo.toml` 里去掉了 `[[example]]`、`[[test]]`、`[[bench]]`（它们的文件没有拷）。源文件的换行符和上游一样（CRLF）。

## 改了什么

只改了表怎么来，读写的算法一行没动。改过的地方都有 `BAE patch` 注释：

| 文件 | 改动 |
| --- | --- |
| `src/compression/b44/table.rs` | 整个换掉。上游是两个常量 `EXP_TABLE`、`LOG_TABLE`，各 65,536 个数；现在是 `exp_table()`、`log_table()`，第一次用到时算 |
| `src/compression/b44/mod.rs` | `convert_from_linear`、`convert_to_linear` 多收一张表；`decompress`、`compress` 每个通道取一次表（`let table = …`），不在每个小块里取，小块里的活和上游一样多；`mod table` 上的 `rustfmt::skip` 去掉 |
| `src/compression/dwa/lossy_dct/transfer_curve.rs` | `to_nonlinear_table`、`to_linear_table` 的 `OnceLock<[u16; 65536]>` 改成 `OnceLock<Box<…>>`，填表的循环换成公用的 `half_table` |
| `src/compression/half_table.rs` | 新文件：给 65,536 个半精度数各算一个值，放在堆上 |
| `src/compression/mod.rs` | 加一行 `mod half_table;` |

## 为什么

四张表各 128 KB，都在可执行文件里：B44 的两张是常量；DWA 的两张本来就是第一次用到时才填，但 `static OnceLock<[u16; 65536]>` 的“还没填”不是全零的字节，链接器只好把 128 KB 的零存进文件。改完 `bae` 在 Windows 和 macOS 上各小 0.5 MiB（2026-12-30）。

算出来的数和 OpenEXR 的 `b44ExpLogTable.h` 一个不差：`the_tables_are_openexrs` 比两张表的指纹，指纹是从上游的常量算的。要先用 64 位算，经过 32 位再到半精度，直接从 64 位到半精度有 3 个数差最末一位。

每张表只算一次。`OnceLock` 让同时要用的线程等第一个算完，谁也看不到半张表（`a_table_is_made_once_whoever_asks`）。

## 以后升级怎么办

1. 先看上游是否已经不在程序里放这四张表；是的话，删掉这份拷贝和根 `Cargo.toml` 里的 `exr` 补丁行、`exclude` 里的 `vendor/exr`。
2. 否则把新版本从 `~/.cargo/registry/src/*/exr-<版本>` 拷过来替换本目录（同样的文件），照上表重做，保留本文件、`half_table.rs` 和 `b44/table.rs`。
3. 跑 `cargo test --manifest-path vendor/exr/Cargo.toml --lib`，再把上游 `tests/images/valid` 里的图用新旧两份各读一遍，要逐个数一样。
