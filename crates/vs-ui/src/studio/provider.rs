use super::Stop;
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    process::{Command, Stdio},
    sync::atomic::Ordering,
    time::{Duration, Instant},
};
pub(super) fn request(
    i: usize,
    local: bool,
    key: String,
    model: String,
    prompt: String,
    stop: Stop,
) -> Result<String, String> {
    if local && i == 0 {
        return codex(&prompt, &stop).map_err(|e| format!("Codex · {e} · codex login"));
    }
    if local && i == 1 {
        return super::mcp::ask(&prompt, &stop);
    }
    let key = if key.trim().is_empty() {
        std::env::var(["OPENAI_API_KEY", "ANTHROPIC_API_KEY", "OPENCODE_GO_API_KEY"][i])
            .map_err(|_| "API key".to_string())?
    } else {
        key
    };
    let url = [
        "https://api.openai.com/v1/chat/completions",
        "https://api.anthropic.com/v1/messages",
        "https://opencode.ai/inference/go/openai/v1/chat/completions",
    ][i];
    let agent = ureq::Agent::config_builder()
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(90)))
        .build()
        .new_agent();
    let mut req = agent.post(url).header("Content-Type", "application/json");
    if i == 1 {
        req = req
            .header("x-api-key", key.trim())
            .header("anthropic-version", "2023-06-01")
    } else {
        req = req.header("Authorization", format!("Bearer {}", key.trim()))
    }
    if i == 2 {
        static SESSION: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        req = req.header(
            "x-opencode-session",
            SESSION
                .get_or_init(|| {
                    format!(
                        "ses_{:032x}",
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_nanos()
                    )
                })
                .as_str(),
        );
    }
    let body = json!({"model":model.trim(),"messages":[{"role":"user","content":prompt}],"max_tokens":900});
    let raw = req
        .send(body.to_string().as_str())
        .and_then(|mut r| r.body_mut().read_to_string())
        .map_err(|e| match e {
            ureq::Error::StatusCode(c) => format!("HTTP {c}"),
            _ => "API · connection / key".into(),
        })?;
    decode(&raw)
}
fn decode(raw: &str) -> Result<String, String> {
    let v: Value = serde_json::from_str(raw).map_err(|_| "JSON")?;
    v.pointer("/choices/0/message/content")
        .or_else(|| v.pointer("/content/0/text"))
        .and_then(Value::as_str)
        .filter(|s| s.len() <= 8192)
        .map(str::to_string)
        .ok_or("API · invalid response".into())
}
fn command() -> Command {
    #[cfg(not(windows))]
    let cmd = Command::new("codex");
    #[cfg(windows)]
    {
        let mut cmd = Command::new("codex");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            if let Some(script) = std::env::var_os("PATH").and_then(|p| {
                std::env::split_paths(&p)
                    .chain(
                        std::env::var_os("APPDATA")
                            .map(|v| std::path::PathBuf::from(v).join("npm")),
                    )
                    .map(|d| d.join("node_modules/@openai/codex/bin/codex.js"))
                    .find(|p| p.is_file())
            }) {
                cmd = Command::new("node");
                cmd.arg(script);
            }
            cmd.creation_flags(0x08000000);
        }
        return cmd;
    }
    #[cfg(not(windows))]
    cmd
}
pub(super) fn status() -> bool {
    let Ok(result) = command()
        .args(["login", "status"])
        .stdin(Stdio::null())
        .output()
    else {
        return false;
    };
    result.status.success()
        && [result.stdout, result.stderr].iter().any(|out| {
            String::from_utf8_lossy(out)
                .to_lowercase()
                .contains("chatgpt")
        })
}
fn codex(s: &str, stop: &Stop) -> std::io::Result<String> {
    let dir = tempfile::tempdir()?;
    let out = tempfile::tempfile()?;
    let mut cmd = command();
    let mut child = cmd
        .args([
            "exec",
            "--ignore-user-config",
            "--ephemeral",
            "--disable",
            "shell_tool",
            "--skip-git-repo-check",
            "--sandbox",
            "read-only",
            "--json",
            "-",
        ])
        .current_dir(dir.path())
        .env_remove("ANTHROPIC_API_KEY")
        .env_remove("OPENAI_API_KEY")
        .env_remove("CODEX_API_KEY")
        .env_remove("OPENCODE_GO_API_KEY")
        .stdin(Stdio::piped())
        .stderr(Stdio::null())
        .stdout(out.try_clone()?)
        .spawn()?;
    let now = Instant::now();
    let write = child.stdin.take().unwrap().write_all(s.as_bytes());
    loop {
        if write.is_err() || stop.load(Ordering::Relaxed) || now.elapsed().as_secs() > 120 {
            let _ = child.kill();
            let _ = child.wait();
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        if let Some(status) = child.try_wait()? {
            if !status.success() {
                return Err(std::io::Error::other(status.to_string()));
            }
            break;
        }
        std::thread::sleep(Duration::from_millis(100))
    }
    use std::io::Seek;
    let mut out = out;
    out.rewind()?;
    let mut raw = String::new();
    out.take(1024 * 1024).read_to_string(&mut raw)?;
    raw.lines()
        .rev()
        .filter_map(|s| serde_json::from_str::<Value>(s).ok())
        .find(|v| v["type"] == "item.completed" && v["item"]["type"] == "agent_message")
        .and_then(|v| v["item"]["text"].as_str().map(str::to_owned))
        .ok_or(std::io::ErrorKind::InvalidData.into())
}
#[cfg(test)]
mod tests {
    #[test]
    fn replies() {
        for raw in [
            r#"{"choices":[{"message":{"content":"mean(x)"}}]}"#,
            r#"{"content":[{"type":"text","text":"mean(x)"}]}"#,
        ] {
            assert_eq!(super::decode(raw).unwrap(), "mean(x)")
        }
        assert!(super::decode("{}").is_err())
    }
    #[test]
    #[ignore = "uses ChatGPT login"]
    fn live() {
        let r = super::codex("Output just lm(y ~ x)", &Default::default()).unwrap();
        assert!(r.contains("lm(y ~ x)"), "{r}")
    }
}
