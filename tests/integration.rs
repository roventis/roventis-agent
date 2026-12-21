#![allow(clippy::field_reassign_with_default)]
//! Tests. Mock server below is TEST-ONLY (not a real model).
use roventis_agent::agent::{Agent, Event};
use roventis_agent::config::Config;
use roventis_agent::instant::{parse, Instant};
use roventis_agent::llm::LlmClient;
use roventis_agent::tools::{self, ToolRunner};
use serde_json::json;
use std::io::{Read, Write};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

#[test]
fn parse_fenced_tool() {
    let (calls, errs) = tools::parse_text_tool_calls(
        "```tool\n{\"tool\":\"shell\",\"arguments\":{\"command\":\"dir\"}}\n```",
    );
    assert_eq!(calls[0].0, "shell");
    assert!(errs.is_empty());
}
#[test]
fn parse_tag_and_bare() {
    let (c, _) = tools::parse_text_tool_calls(
        "<tool_call>{\"name\":\"read_file\",\"arguments\":{\"path\":\"a.txt\"}}</tool_call>",
    );
    assert_eq!(c[0].1["path"], "a.txt");
    let (c, _) =
        tools::parse_text_tool_calls("{\"tool\":\"git\",\"arguments\":{\"action\":\"status\"}}");
    assert_eq!(c[0].0, "git");
}
#[test]
fn parse_malformed_recovers() {
    let (c, e) = tools::parse_text_tool_calls("```tool\n{\"tool\": shell, bad}\n```");
    assert!(c.is_empty() && !e.is_empty());
    let (c, e) = tools::parse_text_tool_calls("```tool\n{\"tool\":\"nuke\",\"arguments\":{}}\n```");
    assert!(c.is_empty() && e[0].contains("Unknown"));
    let (c, e) = tools::parse_text_tool_calls("```json\n{\"x\":1}\n```");
    assert!(c.is_empty() && e.is_empty());
}
#[test]
fn approval_defaults() {
    assert!(tools::needs_approval("shell", false));
    assert!(tools::needs_approval("write_file", false));
    assert!(tools::needs_approval("pilot_click", false));
    assert!(!tools::needs_approval("read_file", false));
    assert!(!tools::needs_approval("shell", true));
    // sensitive Pilot actions ask even with auto-approve (checked in agent via is_sensitive)
    assert!(tools::is_sensitive(
        "pilot_click",
        &json!({"name":"Delete file"})
    ));
    assert!(!tools::is_sensitive("pilot_click", &json!({"name":"Save"})));
    assert!(tools::looks_like_secret("4111 1111 1111 1111"));
    assert!(!tools::looks_like_secret("hello world"));
}
#[test]
fn instant_commands() {
    assert_eq!(parse("what time is it"), Some(Instant::Time));
    assert_eq!(parse("volume up"), Some(Instant::VolumeUp));
    assert_eq!(
        parse("open chrome"),
        Some(Instant::OpenApp("chrome".into()))
    );
    assert_eq!(parse("brightness 70"), Some(Instant::Brightness(70)));
    assert_eq!(parse("lock pc"), Some(Instant::Lock));
    assert_eq!(
        parse("remind me in 10 minutes to drink water"),
        Some(Instant::Reminder(10, "drink water".into()))
    );
    assert_eq!(parse("explain quantum physics in detail please"), None);
}
#[test]
fn config_validate() {
    assert!(Config::default().validate().is_empty());
    let mut c = Config::default();
    c.endpoint = "ftp://x".into();
    assert!(!c.validate().is_empty());
}

fn tmpdir() -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("ra-test-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&d);
    d
}

#[tokio::test]
async fn sandbox_and_tools() {
    let root = tmpdir();
    std::fs::write(root.join("a.txt"), "hello world\nsecond").unwrap();
    let r = ToolRunner::new(root.to_str().unwrap());
    assert!(r
        .run("read_file", &json!({"path":"a.txt"}))
        .await
        .output
        .contains("hello"));
    let res = r.run("read_file", &json!({"path":"../secret.txt"})).await;
    assert!(!res.ok && res.output.contains("outside workspace"));
    assert!(
        !r.run("write_file", &json!({"path":"/tmp/evil.txt","content":"x"}))
            .await
            .ok
    );
    assert!(
        r.run("write_file", &json!({"path":"b.txt","content":"one"}))
            .await
            .ok
    );
    assert!(
        r.run(
            "patch_file",
            &json!({"path":"b.txt","old_text":"one","new_text":"two"})
        )
        .await
        .ok
    );
    assert_eq!(std::fs::read_to_string(root.join("b.txt")).unwrap(), "two");
    assert!(r
        .run("list_files", &json!({}))
        .await
        .output
        .contains("a.txt"));
    assert!(r
        .run("search_files", &json!({"query":"hello"}))
        .await
        .output
        .contains("a.txt:1"));
    assert!(r
        .run("shell", &json!({"command":"echo hi"}))
        .await
        .output
        .contains("exit=0"));
    assert!(!r.run("nope", &json!({})).await.ok);
    assert!(!r.run("shell", &json!({"_raw":"{bad"})).await.ok);
}

/// TEST-ONLY mock OpenAI-compatible server.
fn mock_server() -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut s) = stream else { continue };
            std::thread::spawn(move || {
                let mut buf = vec![0u8; 65536];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                if req.contains("/models") {
                    let body = r#"{"data":[{"id":"mock-qwen-test-only"}]}"#;
                    let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
                                   body.len(), body);
                    return;
                }
                let body = if req.contains("List defects") {
                    "data: {\"choices\":[{\"delta\":{\"content\":\"PASS verified\"}}]}\n\ndata: [DONE]\n\n".to_string()
                } else if req.contains("numbered plan") {
                    "data: {\"choices\":[{\"delta\":{\"content\":\"1. Inspect\\n2. Report\"}}]}\n\ndata: [DONE]\n\n".to_string()
                } else if req.contains("TOOL RESULT") {
                    "data: {\"choices\":[{\"delta\":{\"content\":\"Done, saw result with a.txt\"}}]}\n\ndata: [DONE]\n\n".to_string()
                } else if req.contains("texttool") {
                    "data: {\"choices\":[{\"delta\":{\"content\":\"```tool\\n{\\\"tool\\\":\\\"list_files\\\",\\\"arguments\\\":{}}\\n```\"}}]}\n\ndata: [DONE]\n\n".to_string()
                } else if req.contains("list") && req.contains("\"tools\"") {
                    "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"c1\",\"function\":{\"name\":\"list_files\",\"arguments\":\"{}\"}}]}}]}\n\ndata: [DONE]\n\n".to_string()
                } else {
                    "data: {\"choices\":[{\"delta\":{\"content\":\"Hello \"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"mock.\"}}]}\n\ndata: [DONE]\n\n".to_string()
                };
                let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{}\r\n0\r\n\r\n",
                               body.len(), body);
            });
        }
    });
    // Wait until the listener actually accepts (Windows CI race).
    for _ in 0..100 {
        if std::net::TcpStream::connect(("127.0.0.1", port)).is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    format!("http://127.0.0.1:{port}/v1")
}

fn test_cfg(url: &str) -> Config {
    let mut c = Config::default();
    c.endpoint = url.into();
    c.model = "mock-qwen-test-only".into();
    c.workspace_root = tmpdir().to_string_lossy().to_string();
    std::fs::write(tmpdir().join("a.txt"), "hello").unwrap();
    c
}
fn make_agent(cfg: Config, approve: bool, events: Arc<std::sync::Mutex<Vec<String>>>) -> Agent {
    Agent {
        client: LlmClient::new(&cfg),
        cfg,
        approval: Arc::new(move |_, _, _| approve),
        on_event: Arc::new(move |ev| {
            let label = match ev {
                Event::Token(_) => "token",
                Event::ToolCall { .. } => "tool_call",
                Event::ToolResult { .. } => "tool_result",
                Event::Denied(_) => "denied",
                Event::AgentLabel(_) => "agent",
                _ => "other",
            };
            events.lock().unwrap().push(label.into());
        }),
        cancel: Arc::new(AtomicBool::new(false)),
    }
}

#[tokio::test]
async fn mock_connection_streaming_tools_multi() {
    let url = mock_server();
    let cfg = test_cfg(&url);
    let (ok, msg) = LlmClient::new(&cfg).test_connection().await;
    assert!(ok && msg.contains("mock-qwen-test-only"), "{msg}");

    let events = Arc::new(std::sync::Mutex::new(Vec::new()));
    let agent = make_agent(cfg.clone(), true, events.clone());
    let out = agent
        .run(&[("user".into(), "hi".into())], "chat", "")
        .await
        .unwrap();
    assert_eq!(out, "Hello mock.");

    let agent = make_agent(cfg.clone(), true, events.clone());
    let out = agent
        .run(&[("user".into(), "list my files".into())], "computer", "")
        .await
        .unwrap();
    assert!(out.contains("a.txt"), "{out}");

    let agent = make_agent(cfg.clone(), true, events.clone());
    let out = agent
        .run(&[("user".into(), "texttool please".into())], "computer", "")
        .await
        .unwrap();
    assert!(out.contains("a.txt"), "{out}");

    let agent = make_agent(cfg.clone(), true, events.clone());
    let out = agent.run_multi("list files and report").await.unwrap();
    assert!(out.contains("PASS"), "{out}");
    let ev = events.lock().unwrap();
    assert!(ev.iter().filter(|e| *e == "agent").count() >= 3);
    assert!(ev.contains(&"tool_call".to_string()));
}

#[test]
fn security_ssrf_guard() {
    assert!(tools::is_private_host("127.0.0.1"));
    assert!(tools::is_private_host("192.168.1.1"));
    assert!(tools::is_private_host("169.254.169.254"));
    assert!(tools::is_private_host("localhost"));
    assert!(!tools::is_private_host("example.com"));
    assert!(tools::validate_public_url("http://127.0.0.1:1234/v1/models").is_err());
    assert!(tools::validate_public_url("https://example.com/page").is_ok());
    assert!(tools::validate_public_url("file:///etc/passwd").is_err());
}
#[test]
fn security_sensitive_shell_and_approvals() {
    assert!(tools::is_sensitive(
        "shell",
        &json!({"command":"Remove-Item -Recurse C:\\\\x"})
    ));
    assert!(!tools::is_sensitive("shell", &json!({"command":"dir"})));
    assert!(tools::needs_approval("clipboard_read", false));
    assert!(tools::needs_approval("screenshot", false));
    assert!(roventis_agent::instant::open_target("chrome\" & calc", None).is_err());
}
