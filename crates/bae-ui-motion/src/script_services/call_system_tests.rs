//! Exercise the real shell, including its own parsing of an already quoted command.
use super::call_system;
use std::fs;

#[cfg(windows)]
#[test]
fn call_system_decodes_system_output() {
    use bae_platform::code_page;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("output.txt");
    let bytes = code_page::encode(0, "中文 café").unwrap();
    let expected = code_page::decode(0, &bytes).unwrap();
    fs::write(&path, bytes).unwrap();
    assert_eq!(
        call_system(&format!(r#"type "{}""#, path.display())).unwrap(),
        expected
    );
}

#[test]
fn call_system_preserves_quoted_arguments_and_shell_operators() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("带 空格 (音频)");
    fs::create_dir(&folder).unwrap();
    let source = dir.path().join("probe.rs");
    let exe = folder.join("声音 (probe).exe");
    let input = folder.join("中文 输入.mp3");
    let output = folder.join("录音 (out).wav");
    let log = folder.join("两路 输出.txt");
    fs::write(
        &source,
        r#"fn main() {
            let args: Vec<_> = std::env::args().skip(1).collect();
            let text = args.join("\n");
            std::fs::write(args.last().unwrap(), &text).unwrap();
            println!("{text}");
            eprintln!("diagnostic");
        }"#,
    )
    .unwrap();
    assert!(
        std::process::Command::new("rustc")
            .arg(source)
            .arg("-o")
            .arg(&exe)
            .status()
            .unwrap()
            .success()
    );
    let line = format!(
        r#""{}" -i "{}" -filter:a "atempo=1.25" "{}""#,
        exe.display(),
        input.display(),
        output.display()
    );
    let args = format!(
        "-i\n{}\n-filter:a\natempo=1.25\n{}",
        input.display(),
        output.display()
    );
    let direct = if cfg!(windows) {
        args.clone()
    } else {
        format!("diagnostic\n{args}")
    };
    let shell = if cfg!(windows) {
        format!(r#"cmd.exe /c "{line}""#)
    } else {
        format!("/bin/sh -c '{line}'")
    };
    let filter = if cfg!(windows) { "findstr" } else { "grep" };
    let redirected = format!(
        r#"{line} > "{}" 2>&1 && echo ok | {filter} ok"#,
        log.display()
    );
    let mut actual = Vec::new();
    for command in [line, shell, redirected] {
        let reply = call_system(&command).unwrap();
        let file = fs::read_to_string(&output).unwrap_or_default();
        actual.push((file, reply.as_str().unwrap().trim().to_owned()));
        if output.exists() {
            fs::remove_file(&output).unwrap();
        }
    }
    assert_eq!(
        actual,
        [
            (args.clone(), direct.clone()),
            (args.clone(), direct),
            (args.clone(), "ok".to_owned())
        ]
    );
    assert_eq!(
        fs::read_to_string(log).unwrap(),
        format!("{args}\ndiagnostic\n")
    );
}
