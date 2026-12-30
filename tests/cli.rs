use std::{
    fs,
    io::{Read, Write},
    process::{Command, Output, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    sync::mpsc,
    time::Duration,
};

static NEXT_TEMP_FILE: AtomicU64 = AtomicU64::new(0);

const CLI: &str = env!("CARGO_BIN_EXE_potoo-calango");

fn run(source: &str, input: &str) -> Output {
    let unique = NEXT_TEMP_FILE.fetch_add(1, Ordering::Relaxed);
    let process = std::process::id();
    let path = std::env::temp_dir().join(format!("potoo-calango-{process}-{unique}.clg"));
    fs::write(&path, source).unwrap();

    let mut child = Command::new(CLI)
        .arg(&path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    fs::remove_file(path).unwrap();
    output
}

#[test]
fn runs_a_simple_source_file() {
    let output = run(
        "algoritmo exemplo;\nprincipal\ninteiro valor;\nescreval(\"Olá, Calango!\");\nfimPrincipal\n",
        "",
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8(output.stdout).unwrap(), "Olá, Calango!\n");
}

#[test]
fn routes_terminal_input_and_output() {
    let output = run(
        "algoritmo exemplo;\nprincipal\ninteiro valor;\nleia(valor);\nescreval(valor);\nfimPrincipal\n",
        "7\n",
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("7"));
}

#[test]
fn flushes_program_output_before_waiting_for_input() {
    let unique = NEXT_TEMP_FILE.fetch_add(1, Ordering::Relaxed);
    let path =
        std::env::temp_dir().join(format!("potoo-calango-{}-{unique}.clg", std::process::id()));
    fs::write(
        &path,
        "algoritmo exemplo;\nprincipal\ninteiro valor;\nescreva(\"READY\");\nleia(valor);\nescreval(valor);\nfimPrincipal\n",
    )
    .unwrap();
    let mut child = Command::new(CLI)
        .arg(&path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = child.stdout.take().unwrap();
    let (ready_sender, ready_receiver) = mpsc::channel();
    let reader = std::thread::spawn(move || {
        let mut output = Vec::new();
        let mut ready = [0; 5];
        let status = stdout.read_exact(&mut ready);
        let _ = ready_sender.send(status.is_ok());
        output.extend(ready);
        stdout.read_to_end(&mut output).unwrap();
        output
    });

    if ready_receiver.recv_timeout(Duration::from_secs(3)).is_err() {
        let _ = child.kill();
        let _ = child.wait();
        let _ = fs::remove_file(&path);
        panic!("program output was not flushed before input was requested");
    }
    stdin.write_all(b"42\n").unwrap();
    drop(stdin);
    let status = child.wait().unwrap();
    let output = reader.join().unwrap();
    let _ = fs::remove_file(path);

    assert!(status.success());
    assert_eq!(output, b"READY42\n");
}

#[test]
fn reports_source_diagnostics_with_a_failure_status() {
    let output = run("@", "");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("1:1"));
}

#[cfg(target_os = "linux")]
#[test]
fn reports_a_failed_stdout_device() {
    let unique = NEXT_TEMP_FILE.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "potoo-calango-full-{}-{unique}.clg",
        std::process::id()
    ));
    fs::write(
        &path,
        "algoritmo teste; principal escreval(\"abc\"); fimPrincipal",
    )
    .unwrap();
    let full = fs::OpenOptions::new()
        .write(true)
        .open("/dev/full")
        .unwrap();
    let output = Command::new(CLI)
        .arg(&path)
        .stdout(Stdio::from(full))
        .stderr(Stdio::piped())
        .output()
        .unwrap();
    fs::remove_file(path).unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("cannot write standard output"));
}
