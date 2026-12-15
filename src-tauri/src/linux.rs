use crate::runner::{Result, err};
use portable_pty::{CommandBuilder, MasterPty, PtySize, native_pty_system};
use std::{
    io::{Read, Write},
    path::PathBuf,
    sync::{Arc, Mutex},
};
use tauri::{State, ipc::Channel};
use tokio::process::Command;

const CONFIG: &str = include_str!("linux.yaml");
const LOGIN: &str =
    "mkdir -p /home/oxide/workspace && cd /home/oxide/workspace && exec /bin/bash -il";

struct Terminal {
    master: Box<dyn MasterPty + Send>,
    input: Box<dyn Write + Send>,
}

#[derive(Default)]
pub struct Linux {
    // Serialize boot, shutdown and deletion even when quit arrives mid-boot.
    started: tokio::sync::Mutex<bool>,
    terminal: Arc<Mutex<Option<Terminal>>>,
}

#[cfg(test)]
fn home() -> Result<PathBuf> {
    tests::TEST_HOME
        .get()
        .cloned()
        .ok_or("Missing test directory".into())
}

#[cfg(not(test))]
fn home() -> Result<PathBuf> {
    Ok(
        PathBuf::from(std::env::var_os("HOME").ok_or("Missing home directory")?)
            .join(".oxide-lima"),
    )
}

// Production resolves both assets relative to the signed application. Never
// search PATH or use the developer's checkout for a missing bundled runtime.
pub fn runtime() -> Result<PathBuf> {
    #[cfg(test)]
    if let Some(dir) = std::env::var_os("OXIDE_TEST_RUNTIME") {
        return Ok(dir.into());
    }
    let exe = std::env::current_exe().map_err(err)?;
    let dir = exe.parent().ok_or("Missing executable directory")?;
    if dir.ends_with("Contents/MacOS") {
        return Ok(dir.parent().unwrap().join("Resources/runtime"));
    }
    #[cfg(any(debug_assertions, test))]
    return Ok(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/oxide-runtime"));
    #[cfg(not(any(debug_assertions, test)))]
    Err("Open Oxide.app to use the bundled Linux runtime.".into())
}

async fn lima(args: &[&str]) -> Result<String> {
    let exe = runtime()?.join("bin/limactl");
    if !exe.is_file() {
        return Err(
            "The bundled Lima runtime is missing. Reopen an intact copy of Oxide.app.".into(),
        );
    }
    #[cfg(test)]
    let user_home = home()?.into_os_string();
    #[cfg(not(test))]
    let user_home = std::env::var_os("HOME").ok_or("Missing home directory")?;
    let out = Command::new(exe)
        .env_clear()
        .env("HOME", user_home)
        .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
        .env("LANG", "en_US.UTF-8")
        .env("LIMA_HOME", home()?)
        .args(args)
        .output()
        .await
        .map_err(err)?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr)
            .lines()
            .rev()
            .take(4)
            .collect::<Vec<_>>()
            .join("\n"));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

async fn stopped() -> Result<bool> {
    Ok(lima(&["list", "--format", "{{.Status}}", "linux"]).await? == "Stopped")
}

async fn boot() -> Result<()> {
    if home()?.join("linux/lima.yaml").is_file() {
        return lima(&["start", "-y", "linux"]).await.map(drop);
    }
    let mut file = tempfile::Builder::new()
        .suffix(".yaml")
        .tempfile()
        .map_err(err)?;
    let disk = runtime()?.join("debian.qcow2");
    if !disk.is_file() {
        return Err("Debian image missing from Oxide.app. Reopen an intact copy.".into());
    }
    let config = CONFIG.replace(
        "__OXIDE_DEBIAN_IMAGE__",
        &serde_json::to_string(&disk).map_err(err)?,
    );
    file.write_all(config.as_bytes()).map_err(err)?;
    lima(&[
        "start",
        "-y",
        "--name=linux",
        file.path().to_str().ok_or("Invalid config path")?,
    ])
    .await
    .map(drop)
}

fn size(cols: u16, rows: u16) -> PtySize {
    PtySize {
        cols: cols.clamp(2, 500),
        rows: rows.clamp(1, 250),
        ..Default::default()
    }
}

fn connect(
    vm: &Linux,
    dims: PtySize,
    mut emit: impl FnMut(Vec<u8>) -> bool + Send + 'static,
) -> Result<()> {
    let state = vm.terminal.clone();
    let mut slot = state.lock().map_err(err)?;
    if slot.is_some() {
        return Err("Terminal already connected".into());
    }
    let pair = native_pty_system().openpty(dims).map_err(err)?;
    // No local shell, SSH escape commands, agent forwarding or user SSH config.
    let mut cmd = CommandBuilder::new("/usr/bin/ssh");
    cmd.env_clear();
    cmd.env("TERM", "xterm-256color");
    cmd.env("LANG", "en_US.UTF-8");
    cmd.args(["-tt", "-e", "none", "-a", "-x", "-F"]);
    cmd.arg(home()?.join("linux/ssh.config"));
    cmd.args(["lima-linux", LOGIN]);
    let mut reader = pair.master.try_clone_reader().map_err(err)?;
    let input = pair.master.take_writer().map_err(err)?;
    let mut child = pair.slave.spawn_command(cmd).map_err(err)?;
    drop(pair.slave);
    *slot = Some(Terminal {
        master: pair.master,
        input,
    });
    drop(slot);
    std::thread::spawn(move || {
        let mut buf = [0; 8192];
        while let Ok(n) = reader.read(&mut buf) {
            if n == 0 || !emit(buf[..n].to_vec()) {
                break;
            }
        }
        let _ = child.kill();
        let _ = child.wait();
        if let Ok(mut slot) = state.lock() {
            *slot = None;
        }
        emit(vec![]);
    });
    Ok(())
}

#[tauri::command]
pub async fn linux_open(
    vm: State<'_, Linux>,
    cols: u16,
    rows: u16,
    events: Channel<Vec<u8>>,
) -> Result<()> {
    let mut started = vm.started.lock().await;
    // A user may have shut down Debian from Bash since the last session.
    // Lima treats start on an already running instance as a no-op.
    boot().await?;
    *started = true;
    connect(&vm, size(cols, rows), move |data| events.send(data).is_ok())
}

#[tauri::command]
pub async fn linux_input(vm: State<'_, Linux>, data: String) -> Result<()> {
    let state = vm.terminal.clone();
    tauri::async_runtime::spawn_blocking(move || {
        state
            .lock()
            .map_err(err)?
            .as_mut()
            .ok_or("Terminal disconnected")?
            .input
            .write_all(data.as_bytes())
            .map_err(err)
    })
    .await
    .map_err(err)?
}

#[tauri::command]
pub fn linux_resize(vm: State<Linux>, cols: u16, rows: u16) -> Result<()> {
    if let Some(term) = vm.terminal.lock().map_err(err)?.as_ref() {
        term.master.resize(size(cols, rows)).map_err(err)?;
    }
    Ok(())
}

impl Linux {
    pub async fn shutdown(&self, reset: bool) -> Result<()> {
        let mut started = self.started.lock().await;
        if (*started || reset) && home()?.join("linux/lima.yaml").exists() {
            if !stopped().await? {
                lima(&["stop", "linux"]).await?;
            }
            *started = false;
            if reset {
                lima(&["delete", "-y", "linux"]).await?;
            }
        }
        Ok(())
    }
}

#[tauri::command]
pub async fn linux_stop(vm: State<'_, Linux>, reset: bool) -> Result<()> {
    vm.shutdown(reset).await
}

impl Linux {
    pub async fn ensure(&self) -> Result<()> {
        let mut started = self.started.lock().await;
        if !*started || !home()?.join("linux/ha.pid").is_file() {
            boot().await?;
            *started = true;
        }
        Ok(())
    }
}

pub fn ssh(command: &str) -> Result<Command> {
    let mut cmd = Command::new("/usr/bin/ssh");
    cmd.env_clear()
        .args(["-T", "-e", "none", "-a", "-x", "-F"])
        .arg(home()?.join("linux/ssh.config"))
        .arg("lima-linux")
        .arg(format!(
            "export PATH=/home/oxide/.cargo/bin:$PATH; exec {command}"
        ))
        .kill_on_drop(true);
    Ok(cmd)
}

pub fn python(script: &str) -> Result<Command> {
    ssh(&format!(
        "/usr/bin/python3 -I -c {}",
        shell_words::quote(script)
    ))
}

pub async fn output(mut cmd: Command, input: Vec<u8>) -> Result<String> {
    use tokio::io::AsyncWriteExt;
    let mut child = cmd
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(err)?;
    let mut stdin = child.stdin.take().unwrap();
    let writer = tokio::spawn(async move { stdin.write_all(&input).await });
    let out = child.wait_with_output().await.map_err(err)?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_owned());
    }
    writer.await.map_err(err)?.map_err(err)?;
    String::from_utf8(out.stdout).map_err(err)
}

pub async fn files(req: serde_json::Value) -> Result<serde_json::Value> {
    let data = output(
        python(include_str!("guest.py"))?,
        serde_json::to_vec(&req).map_err(err)?,
    )
    .await?;
    serde_json::from_str(&data).map_err(err)
}

#[tauri::command]
pub async fn linux_files(
    vm: State<'_, Linux>,
    req: serde_json::Value,
) -> Result<serde_json::Value> {
    vm.ensure().await?;
    files(req).await
}

#[cfg(test)]
mod tests {
    use super::*;
    pub(super) static TEST_HOME: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

    #[tokio::test]
    #[ignore = "Boots the bundled Debian image twice in a disposable VM"]
    async fn interactive_shell() {
        let temp = tempfile::Builder::new()
            .prefix("oxide-test-")
            .tempdir_in("/private/tmp")
            .unwrap();
        TEST_HOME.set(temp.path().to_owned()).unwrap();
        let vm = Linux::default();
        for (command, expected) in [
            (
                r#"uname -s; pwd; stty size; find . -mindepth 1; command -v rustc cargo rustup; findmnt -t virtiofs,9p,fuse.sshfs; echo clean > marker; cat marker"#,
                "Linux\r\n/home/oxide/workspace\r\n30 90\r\nclean\r\n",
            ),
            ("cat marker", "clean\r\n"),
        ] {
            boot().await.unwrap();
            *vm.started.lock().await = true;
            let log = run(&vm, command);
            let checks = tokio::spawn(async move {
                if command == "cat marker" {
                    check_workspace().await
                }
            })
            .await;
            vm.shutdown(command == "cat marker").await.unwrap();
            checks.unwrap();
            assert!(log.contains(expected), "{log}");
        }
        assert!(!temp.path().join("linux/lima.yaml").exists());
        // Recreate from the packaged image and exercise shutdown from within
        // Debian, including recovery when the in-memory flag still says live.
        vm.ensure().await.unwrap();
        assert_eq!(
            files(serde_json::json!({"op":"list"})).await.unwrap(),
            serde_json::json!([])
        );
        let _ = output(ssh("sudo -n poweroff").unwrap(), vec![]).await;
        tokio::time::timeout(std::time::Duration::from_secs(30), async {
            while !stopped().await.unwrap_or(false) {
                tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            }
        })
        .await
        .expect("Debian did not shut down");
        vm.ensure().await.unwrap();
        assert_eq!(
            output(ssh("uname -s").unwrap(), vec![])
                .await
                .unwrap()
                .trim(),
            "Linux"
        );
        vm.shutdown(false).await.unwrap();
        vm.shutdown(true).await.unwrap();
        assert!(!temp.path().join("linux/lima.yaml").exists());
    }
    async fn check_workspace() {
        use serde_json::json;
        let listing =
            json!({"op":"seed","path":"book/example","files":{"src/main.rs":"fn main() {}"}});
        files(listing.clone()).await.unwrap();
        files(listing).await.unwrap();
        assert_eq!(
            files(json!({"op":"read","path":"book/example/src/main.rs"}))
                .await
                .unwrap(),
            "fn main() {}"
        );
        let path = "a folder/test ' file.rs";
        files(json!({"op":"write","path":path,"text":"hello"}))
            .await
            .unwrap();
        assert_eq!(
            files(json!({"op":"read","path":path})).await.unwrap(),
            "hello"
        );
        assert!(
            files(json!({"op":"write","path":path,"previous":"wrong","text":"bad"}))
                .await
                .is_err()
        );
        assert!(
            files(json!({"op":"read","path":"../outside"}))
                .await
                .is_err()
        );
        files(json!({"op":"rename","path":path,"dest":"renamed"}))
            .await
            .unwrap();
        files(json!({"op":"remove","path":"renamed"}))
            .await
            .unwrap();
        files(json!({"op":"write","path":"folder/sub/Cargo.toml","text":"[package]"}))
            .await
            .unwrap();
        files(json!({"op":"mkdir","path":"other"})).await.unwrap();
        for (from, to) in [
            ("folder", "folder/sub/folder"),
            ("folder/sub/Cargo.toml", "marker"),
            ("folder", "../outside"),
        ] {
            assert!(
                files(json!({"op":"rename","path":from,"dest":to}))
                    .await
                    .is_err()
            );
        }
        assert_eq!(
            files(json!({"op":"read","path":"marker"})).await.unwrap(),
            "clean\n"
        );
        for (from, to) in [
            ("folder/sub/Cargo.toml", "other/Cargo.toml"),
            ("other/Cargo.toml", "folder/sub/Cargo.toml"),
            ("folder", "other/folder"),
            ("other/folder", "folder"),
        ] {
            files(json!({"op":"rename","path":from,"dest":to}))
                .await
                .unwrap();
        }
        files(json!({"op":"rename","path":"folder","dest":"moved"}))
            .await
            .unwrap();
        assert_eq!(
            files(json!({"op":"read","path":"moved/sub/Cargo.toml"}))
                .await
                .unwrap(),
            "[package]"
        );
        output(
            ssh("ln -s ../book /home/oxide/workspace/moved/link").unwrap(),
            vec![],
        )
        .await
        .unwrap();
        for dest in ["moved/sub/moved", "../outside", "moved/link/invalid", ""] {
            assert!(
                files(json!({"op":"copy","path":"moved","dest":dest}))
                    .await
                    .is_err()
            );
        }
        for (source, dest, expected) in [
            ("moved", "other/moved", "other/moved"),
            ("moved", "moved", "moved copy"),
            ("marker", "other/Cargo.toml", "other/Cargo.toml"),
            (
                "moved/sub/Cargo.toml",
                "other/Cargo.toml",
                "other/Cargo copy.toml",
            ),
            (
                "moved/sub/Cargo.toml",
                "other/Cargo.toml",
                "other/Cargo copy 2.toml",
            ),
        ] {
            assert_eq!(
                files(json!({"op":"copy","path":source,"dest":dest}))
                    .await
                    .unwrap(),
                expected
            );
        }
        for path in [
            "other/moved/sub/Cargo.toml",
            "moved copy/sub/Cargo.toml",
            "other/Cargo copy 2.toml",
        ] {
            assert_eq!(
                files(json!({"op":"read","path":path})).await.unwrap(),
                "[package]"
            );
        }
        assert_eq!(
            files(json!({"op":"read","path":"other/Cargo.toml"}))
                .await
                .unwrap(),
            "clean\n"
        );
        assert!(
            files(json!({"op":"list","path":"moved copy/link"}))
                .await
                .is_err()
        );
        let items = json!([
            {"path":"marker","directory":false},
            {"path":"moved/sub","directory":true},
            {"path":"moved/sub/Cargo.toml","directory":false}
        ]);
        let batch = |operation: &str, folder: &str, items: &serde_json::Value| {
            files(json!({"op":"batch","operation":operation,"folder":folder,"items":items}))
        };
        assert!(batch("copy", "moved/sub", &items).await.is_err());
        let copied = batch("copy", "other", &items).await.unwrap();
        assert_eq!(copied["done"].as_array().unwrap().len(), 2);
        assert!(batch("cut", "other", &items).await.is_err());
        files(json!({"op":"read","path":"marker"})).await.unwrap();
        files(json!({"op":"mkdir","path":"group"})).await.unwrap();
        let subset = json!([
            {"path":"other/marker","directory":false},
            {"path":"other/sub","directory":true}
        ]);
        assert_eq!(
            batch("cut", "group", &subset).await.unwrap()["done"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        files(json!({"op":"read","path":"group/sub/Cargo.toml"}))
            .await
            .unwrap();
        let moved = json!([
            {"path":"group/marker","directory":false},
            {"path":"group/sub","directory":true}
        ]);
        assert_eq!(
            batch("delete", "", &moved).await.unwrap()["done"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        assert_eq!(
            files(json!({"op":"list","path":"group"})).await.unwrap(),
            json!([])
        );
        // Each command starts a new guest process. History and deleted data must survive.
        let undo = || files(json!({"op":"undo"}));
        let redo = || files(json!({"op":"redo"}));
        output(
            ssh("touch /home/oxide/workspace/group/sub").unwrap(),
            vec![],
        )
        .await
        .unwrap();
        assert!(undo().await.is_err());
        assert_eq!(
            files(json!({"op":"list","path":"group"}))
                .await
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            1
        );
        files(json!({"op":"remove","path":"group/sub"}))
            .await
            .unwrap();
        assert_eq!(undo().await.unwrap()["label"], "deletion");
        assert_eq!(
            files(json!({"op":"read","path":"group/sub/Cargo.toml"}))
                .await
                .unwrap(),
            "[package]"
        );
        assert_eq!(
            files(json!({"op":"read","path":"group/marker"}))
                .await
                .unwrap(),
            "clean\n"
        );
        assert_eq!(undo().await.unwrap()["label"], "move");
        files(json!({"op":"read","path":"other/sub/Cargo.toml"}))
            .await
            .unwrap();
        assert_eq!(redo().await.unwrap()["label"], "move");
        assert_eq!(redo().await.unwrap()["label"], "deletion");
        assert_eq!(
            files(json!({"op":"list","path":"group"})).await.unwrap(),
            json!([])
        );
        undo().await.unwrap();
        files(json!({"op":"rename","path":"group/marker","dest":"group/new"}))
            .await
            .unwrap();
        assert_eq!(redo().await.unwrap()["label"], "");
        assert_eq!(undo().await.unwrap()["label"], "rename");
        assert_eq!(redo().await.unwrap()["label"], "rename");
        files(json!({"op":"write","path":"group/new","previous":"clean\n","text":"edited"}))
            .await
            .unwrap();
        undo().await.unwrap();
        assert_eq!(
            files(json!({"op":"read","path":"group/marker"}))
                .await
                .unwrap(),
            "edited"
        );
        batch("copy", "", &moved).await.unwrap();
        assert_eq!(undo().await.unwrap()["label"], "copy");
        assert!(files(json!({"op":"list","path":"sub"})).await.is_err());
        assert_eq!(redo().await.unwrap()["label"], "copy");
        files(json!({"op":"read","path":"sub/Cargo.toml"}))
            .await
            .unwrap();
        files(json!({"op":"write","path":"created.rs","text":"hello"}))
            .await
            .unwrap();
        assert_eq!(undo().await.unwrap()["label"], "creation");
        assert!(
            files(json!({"op":"read","path":"created.rs"}))
                .await
                .is_err()
        );
        redo().await.unwrap();
        assert_eq!(
            files(json!({"op":"read","path":"created.rs"}))
                .await
                .unwrap(),
            "hello"
        );
        for path in ["", ".", "../outside", "moved/link", "moved/link/example"] {
            assert!(
                files(json!({"op":"remove_tree","path":path}))
                    .await
                    .is_err()
            );
        }
        assert!(files(json!({"op":"remove","path":"moved"})).await.is_err());
        files(json!({"op":"remove_tree","path":"moved"}))
            .await
            .unwrap();
        assert!(files(json!({"op":"list","path":"moved"})).await.is_err());
        files(json!({"op":"read","path":"book/example/src/main.rs"}))
            .await
            .unwrap();
        crate::analyzer::check("").await;
        if std::env::var_os("OXIDE_TEST_RUST").is_some() {
            output(ssh("sudo apt-get update").unwrap(), vec![])
                .await
                .unwrap();
            output(ssh("sudo env DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends cargo rustfmt gcc libc6-dev").unwrap(),vec![]).await.unwrap();
            let formatted = output(
                ssh("rustfmt --edition 2024 --emit stdout").unwrap(),
                b"fn main(){}".to_vec(),
            )
            .await
            .unwrap();
            assert!(formatted.contains("fn main() {}"));
            crate::runner::practice().await;
            crate::analyzer::check("practice/src/main.rs").await;
        }
    }
    fn run(vm: &Linux, command: &str) -> String {
        let (tx, rx) = std::sync::mpsc::channel();
        connect(vm, size(90, 30), move |bytes| tx.send(bytes).is_ok()).unwrap();
        let mut log = String::new();
        let mut sent = false;
        loop {
            let data = rx.recv_timeout(std::time::Duration::from_secs(15)).unwrap();
            if data.is_empty() {
                break;
            }
            log.push_str(&String::from_utf8_lossy(&data));
            if !sent && log.contains("$ ") {
                sent = true;
                writeln!(
                    vm.terminal.lock().unwrap().as_mut().unwrap().input,
                    "{command}; exit"
                )
                .unwrap();
            }
        }
        log
    }
}
