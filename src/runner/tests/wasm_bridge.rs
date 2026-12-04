use super::*;

// 把一段 WAT 编译成 base64，供脚本里的 wasm_run 使用。
fn module_base64(wat_source: &str) -> String {
    crate::wasm::base64_encode(&wat::parse_str(wat_source).unwrap())
}

const ECHO: &str = r#"
    (module
      (import "wasi_snapshot_preview1" "fd_read"
        (func $fd_read (param i32 i32 i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "fd_write"
        (func $fd_write (param i32 i32 i32 i32) (result i32)))
      (memory (export "memory") 1)
      (func (export "_start")
        (i32.store (i32.const 0) (i32.const 64))
        (i32.store (i32.const 4) (i32.const 64))
        (drop (call $fd_read (i32.const 0) (i32.const 0) (i32.const 1) (i32.const 8)))
        (i32.store (i32.const 16) (i32.const 64))
        (i32.store (i32.const 20) (i32.load (i32.const 8)))
        (drop (call $fd_write (i32.const 1) (i32.const 16) (i32.const 1) (i32.const 24))))
    )
"#;

const PROC_EXIT: &str = r#"
    (module
      (import "wasi_snapshot_preview1" "proc_exit"
        (func $proc_exit (param i32)))
      (memory (export "memory") 1)
      (func (export "_start")
        (call $proc_exit (i32.const 3)))
    )
"#;

fn source(body: &str, module: &str) -> String {
    format!(
        r#"
import {{ wasm_run, item }} from "@media/core";
export const manifest = {{
  id: "wasm_fixture", name: "WASM Fixture", version: "1.0.0",
  category: "video", domains: ["example.com"], capabilities: {{ media: ["url"] }},
}};
export async function url(ctx) {{
  const out = wasm_run({module:?}, {input:?});
  {body}
}}
"#,
        module = module,
        input = "ping",
        body = body,
    )
}

fn run_source(source: &str) -> Result<Value> {
    let script = Script {
        manifest: inspect(source, Duration::from_millis(500)).unwrap(),
        source: source.to_string(),
    };
    run(
        &script,
        "media.url",
        json!({"url":"https://example.com/1"}),
        Duration::from_secs(5),
    )
}

#[test]
fn wasm_bridge_echoes_stdin_as_title() {
    let result = run_source(&source(
        r#"return item("1", out.stdout, "https://example.com/1", { media_type: "movie" });"#,
        &module_base64(ECHO),
    ))
    .unwrap();
    assert_eq!(result["id"], "1");
    assert_eq!(result["title"], "ping");
    assert_eq!(result["homepage"], "https://example.com/1");
}

#[test]
fn wasm_bridge_surfaces_exit_code() {
    let result = run_source(&source(
        r#"
  if (out.exit_code !== 3) throw new Error("exit_code " + out.exit_code);
  return item("1", "exited " + out.exit_code, "https://example.com/1", { media_type: "movie" });"#,
        &module_base64(PROC_EXIT),
    ))
    .unwrap();
    assert_eq!(result["title"], "exited 3");
}

#[test]
fn wasm_bridge_rejects_invalid_module() {
    let error = run_source(&source(
        r#"return item("1", out.stdout || "unused", "https://example.com/1", {});"#,
        "not base64!",
    ))
    .unwrap_err();
    assert!(error.to_string().contains("base64"), "{error}");
}
