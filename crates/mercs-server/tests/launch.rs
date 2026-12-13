//! **How a server starts** (ADR 0159): the headless binary and the client's
//! server window both start one through `mercs_server::launch`. The binary
//! says its usage and refuses a word as it did before the move; a config
//! written by `Args::config_text` (the window's SAVE) starts the binary;
//! and a server started through `launch::start` listens where it was told
//! and says its end.
//!
//! Archive tests: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-server --test launch -- --include-ignored --test-threads=1
//! ```

use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use mercs_server::cli::Args;
use mercs_server::launch;

fn server() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_mercs-server"));
    c.env_remove("MERCS_PRJ");
    c
}

/// **The binary as before the move**: its usage, a misspelt option, a
/// config file that is not there, each with its exit code.
#[test]
fn the_binary_says_its_usage_and_refuses_what_it_did() {
    let out = server().arg("--help").output().expect("the server runs");
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        format!("{}\n", launch::USAGE)
    );

    let out = server().args(["--pasword", "x"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(
        String::from_utf8_lossy(&out.stderr).trim_end(),
        "mercs-server: --pasword: no such option (--help lists the options)"
    );

    let missing = std::env::temp_dir().join("mercs-launch-no-such.cfg");
    let out = server()
        .args(["--config", missing.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(
        said.starts_with(&format!("mercs-server: --config {}: ", missing.display())),
        "{said}"
    );

    // No archive: the start's first error, as before.
    let out = server()
        .args(["--scene", "bet1scn1", "--plain"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(
        String::from_utf8_lossy(&out.stderr).trim_end(),
        "mercs-server: no archive: pass --prj <MW2.PRJ> or set MERCS_PRJ"
    );
}

/// **A config the window saves starts the headless server**: the options
/// written by `Args::config_text`, the binary started with `--config` and
/// nothing else, listening on the loopback with the config's name, then
/// `quit` on its plain console.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_config_written_as_the_window_saves_it_starts_the_binary() {
    let prj = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    let mut a = Args::default();
    a.set("prj", &prj);
    a.set("scene", "bet1scn1");
    a.set("name", "Config test");
    a.set("bind", "127.0.0.1");
    a.set("port", "0");
    a.set("discovery-port", "0");
    a.set("relief-warm", "0");
    a.set_flag("fresh-cert", true);
    a.set_flag("no-bans", true);
    a.set_flag("plain", true);
    let file = std::env::temp_dir().join(format!("mercs-launch-{}.cfg", std::process::id()));
    std::fs::write(&file, a.config_text(&launch::known_options()).unwrap()).unwrap();
    let mut child = server()
        .args(["--config", file.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    std::thread::spawn(move || {
        use std::io::BufRead;
        for line in std::io::BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let mut said = Vec::new();
    let until = Instant::now() + Duration::from_secs(120);
    while Instant::now() < until {
        let Ok(line) = rx.recv_timeout(Duration::from_millis(200)) else {
            continue;
        };
        let listening = line.contains(" listening on 127.0.0.1:");
        said.push(line);
        if listening {
            break;
        }
    }
    writeln!(stdin, "quit").unwrap();
    drop(stdin);
    let status = child.wait().unwrap();
    said.extend(rx.try_iter());
    let _ = std::fs::remove_file(&file);
    let text = said.join("\n");
    assert!(status.success(), "{text}");
    assert!(
        text.contains("mercs-server: options from ")
            && text.contains("bind, config, discovery-port, fresh-cert, name, no-bans, plain, port, prj, relief-warm, scene"),
        "{text}"
    );
    assert!(
        text.contains("mercs-server: Config test listening on 127.0.0.1:"),
        "{text}"
    );
    assert!(text.contains("discovery off"), "{text}");
    assert!(text.contains("mercs-server: stopping (console)"), "{text}");
    assert!(text.contains("mercs-server: ended after "), "{text}");
}

/// **A server started through `launch::start`** (the window's start)
/// listens where it was told, publishes its status, and says its end.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_server_started_through_launch_listens_and_reports() {
    let args = launch::options(
        [
            "--scene",
            "bet1scn1",
            "--name",
            "Launch test",
            "--bind",
            "127.0.0.1",
            "--port",
            "0",
            "--discovery-port",
            "0",
            "--relief-warm",
            "0",
            "--fresh-cert",
            "--no-bans",
            "--pilots",
            "2",
        ]
        .map(str::to_owned),
    )
    .unwrap();
    let started = launch::start(&args).expect("the server starts");
    assert!(started.listing.is_none(), "no --master, no listing");
    let handle = started.handle;
    let at = handle.local_addr();
    assert!(at.ip().is_loopback() && at.port() != 0, "{at}");
    let until = Instant::now() + Duration::from_secs(30);
    while handle.status().name.is_empty() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
    }
    let status = handle.status();
    assert_eq!(status.name, "Launch test");
    assert_eq!(status.map, "bet1scn1");
    assert_eq!(status.pilot_slots, 2);
    assert_eq!(status.discovery_port, None);
    let report = handle.join();
    let lines = launch::report_lines(&report);
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("mercs-server: ended after ")),
        "{lines:?}"
    );
}
