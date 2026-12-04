//! 通用 WASM 沙箱：用纯 Rust 的 wasmi 解释器执行 WASI preview1 命令模块。
//!
//! 约束目标：不挂载文件系统、不开放网络、内存与执行燃料有上限、stdio 有
//! 上限、调用次数由 runner 的 `__wasm` 桥接单独计数。模块以 base64 传入，
//! 与脚本宿主桥接的 JSON 字符串风格保持一致。

use std::collections::BTreeMap;
use std::io::{self, Write};
use std::sync::{Arc, RwLock};
use std::time::Instant;

use anyhow::{Context, Result, anyhow, bail};
use serde::Deserialize;
use serde_json::{Value, json};
use wasmi::{Config, Engine, Linker, Module, Store, StoreLimits, StoreLimitsBuilder};
use wasmi_wasi::wasi_common::pipe::{ReadPipe, WritePipe};
use wasmi_wasi::{WasiCtx, WasiCtxBuilder, add_to_linker};

/// 单个模块（base64 解码后）的大小上限。
const MAX_MODULE_BYTES: usize = 4 * 1024 * 1024;
/// 标准输入的大小上限。
const MAX_STDIN_BYTES: usize = 1024 * 1024;
/// stdout / stderr 各自的输出上限。
const MAX_OUTPUT_BYTES: usize = 4 * 1024 * 1024;
/// 线性内存的默认上限。
const DEFAULT_MEMORY_LIMIT: usize = 64 * 1024 * 1024;
/// 调用方可请求的最高线性内存上限。
const MAX_MEMORY_LIMIT: usize = 256 * 1024 * 1024;
/// 默认执行燃料预算。
const DEFAULT_FUEL: u64 = 50_000_000;
/// 调用方可请求的最高执行燃料预算。
const MAX_FUEL: u64 = 500_000_000;

/// `__wasm` 调用方传入的 JSON 选项。
#[derive(Debug, Default, Deserialize)]
struct Options {
    /// 入口导出名，默认 `_start`。
    #[serde(default)]
    entry: Option<String>,
    /// argv。留空时 argv[0] 为 `wasm`。
    #[serde(default)]
    args: Vec<String>,
    /// 环境变量。
    #[serde(default)]
    env: BTreeMap<String, String>,
    /// 线性内存上限（字节）。
    #[serde(default)]
    memory_limit: Option<usize>,
    /// 执行燃料预算。
    #[serde(default)]
    fuel: Option<u64>,
    /// stdin 是否为 base64 编码。
    #[serde(default)]
    stdin_base64: bool,
    /// 输出编码：`utf8`（默认）或 `base64`。
    #[serde(default)]
    output: Option<String>,
}

/// wasmi 的宿主状态：WASI 上下文与资源限制器。
struct WasmState {
    wasi: WasiCtx,
    limits: StoreLimits,
}

/// 带输出上限的缓冲区，超过上限后记录并返回错误。
struct CappedBuffer {
    bytes: Vec<u8>,
    limit: usize,
    overflowed: bool,
}

impl CappedBuffer {
    fn new(limit: usize) -> Self {
        Self {
            bytes: Vec::new(),
            limit,
            overflowed: false,
        }
    }
}

impl Write for CappedBuffer {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.bytes.len().saturating_add(buf.len()) > self.limit {
            self.overflowed = true;
            return Err(io::Error::other("wasm output limit exceeded"));
        }
        self.bytes.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// 在一个受限的 WASI 环境里运行 base64 编码的 WASM 命令模块。
///
/// 返回 `{stdout, stderr, stdout_len, stderr_len, exit_code, fuel_left}`；
/// 模块 trap、超限或逃逸预算时返回错误。
pub(crate) fn run(
    module_base64: &str,
    stdin: &str,
    options: &str,
    deadline: Instant,
) -> Result<Value> {
    let opts = parse_options(options)?;
    let output = opts.output.as_deref().unwrap_or("utf8");
    if output != "utf8" && output != "base64" {
        bail!("unknown output encoding {output:?}; expected utf8 or base64");
    }

    let module_bytes = base64_decode(module_base64).context("wasm module is not valid base64")?;
    if module_bytes.is_empty() {
        bail!("wasm module is empty");
    }
    if module_bytes.len() > MAX_MODULE_BYTES {
        bail!("wasm module exceeds {MAX_MODULE_BYTES} bytes");
    }

    let stdin_bytes = if opts.stdin_base64 {
        base64_decode(stdin).context("stdin is not valid base64")?
    } else {
        stdin.as_bytes().to_vec()
    };
    if stdin_bytes.len() > MAX_STDIN_BYTES {
        bail!("wasm stdin exceeds {MAX_STDIN_BYTES} bytes");
    }

    let memory_limit = opts.memory_limit.unwrap_or(DEFAULT_MEMORY_LIMIT);
    if memory_limit == 0 || memory_limit > MAX_MEMORY_LIMIT {
        bail!("memory_limit must be within 1..={MAX_MEMORY_LIMIT}");
    }
    let fuel = opts.fuel.unwrap_or(DEFAULT_FUEL);
    if fuel == 0 || fuel > MAX_FUEL {
        bail!("fuel must be within 1..={MAX_FUEL}");
    }

    if Instant::now() >= deadline {
        bail!("wasm invocation deadline exceeded");
    }

    let mut config = Config::default();
    config.consume_fuel(true);
    let engine = Engine::new(&config);
    let module = Module::new(&engine, module_bytes.as_slice())?;

    let stdout = Arc::new(RwLock::new(CappedBuffer::new(MAX_OUTPUT_BYTES)));
    let stderr = Arc::new(RwLock::new(CappedBuffer::new(MAX_OUTPUT_BYTES)));

    let mut builder = WasiCtxBuilder::new();
    if opts.args.is_empty() {
        builder
            .arg("wasm")
            .map_err(|e| anyhow!("invalid wasm argv: {e}"))?;
    } else {
        builder
            .args(&opts.args)
            .map_err(|e| anyhow!("invalid wasm argv: {e}"))?;
    }
    for (key, value) in &opts.env {
        builder
            .env(key, value)
            .map_err(|e| anyhow!("invalid wasm env: {e}"))?;
    }
    builder
        .stdin(Box::new(ReadPipe::from(stdin_bytes)))
        .stdout(Box::new(WritePipe::from_shared(stdout.clone())))
        .stderr(Box::new(WritePipe::from_shared(stderr.clone())));
    let wasi = builder.build();

    let limits = StoreLimitsBuilder::new()
        .memory_size(memory_limit)
        .table_elements(100_000)
        .instances(8)
        .memories(4)
        .tables(8)
        .trap_on_grow_failure(true)
        .build();

    let mut store = Store::new(&engine, WasmState { wasi, limits });
    store.limiter(|state: &mut WasmState| -> &mut dyn wasmi::ResourceLimiter { &mut state.limits });
    store.set_fuel(fuel)?;

    let mut linker = Linker::<WasmState>::new(&engine);
    add_to_linker(&mut linker, |state: &mut WasmState| &mut state.wasi)?;

    let instance = linker.instantiate_and_start(&mut store, &module)?;

    let entry = opts.entry.as_deref().unwrap_or("_start");
    let func = instance
        .get_typed_func::<(), ()>(&store, entry)
        .with_context(|| format!("wasm module does not export a callable {entry:?}"))?;
    let exit_code = match func.call(&mut store, ()) {
        Ok(()) => 0,
        Err(err) => match err.i32_exit_status() {
            Some(status) => status,
            None => bail!("wasm trapped: {err}"),
        },
    };
    let fuel_left = store.get_fuel()?;

    let (out_bytes, out_overflowed) = snapshot(&stdout)?;
    let (err_bytes, err_overflowed) = snapshot(&stderr)?;
    if out_overflowed {
        bail!("wasm stdout exceeded {MAX_OUTPUT_BYTES} bytes");
    }
    if err_overflowed {
        bail!("wasm stderr exceeded {MAX_OUTPUT_BYTES} bytes");
    }

    if Instant::now() >= deadline {
        bail!("wasm invocation deadline exceeded");
    }

    let (stdout_value, stderr_value) = if output == "base64" {
        (base64_encode(&out_bytes), base64_encode(&err_bytes))
    } else {
        (
            String::from_utf8_lossy(&out_bytes).into_owned(),
            String::from_utf8_lossy(&err_bytes).into_owned(),
        )
    };

    Ok(json!({
        "stdout": stdout_value,
        "stderr": stderr_value,
        "stdout_len": out_bytes.len(),
        "stderr_len": err_bytes.len(),
        "exit_code": exit_code,
        "fuel_left": fuel_left,
    }))
}

fn parse_options(raw: &str) -> Result<Options> {
    if raw.trim().is_empty() {
        return Ok(Options::default());
    }
    serde_json::from_str(raw).context("invalid wasm options")
}

fn snapshot(buffer: &Arc<RwLock<CappedBuffer>>) -> Result<(Vec<u8>, bool)> {
    let guard = buffer
        .read()
        .map_err(|_| anyhow!("wasm output buffer poisoned"))?;
    Ok((guard.bytes.clone(), guard.overflowed))
}

const BASE64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// 标准 base64 编码（带 `=` 填充）。
pub(crate) fn base64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(*chunk.get(1).unwrap_or(&0));
        let b2 = u32::from(*chunk.get(2).unwrap_or(&0));
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(BASE64_ALPHABET[((n >> 18) & 63) as usize] as char);
        out.push(BASE64_ALPHABET[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(BASE64_ALPHABET[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(BASE64_ALPHABET[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// 标准 base64 解码，接受标准字母表与末尾 `=` 填充。
pub(crate) fn base64_decode(text: &str) -> Result<Vec<u8>> {
    let bytes = text.trim().as_bytes();
    if !bytes.len().is_multiple_of(4) {
        bail!("base64 length must be a multiple of 4");
    }
    let quads = bytes.len() / 4;
    let mut out = Vec::with_capacity(quads * 3);
    for (index, quad) in bytes.chunks(4).enumerate() {
        let last = index + 1 == quads;
        let mut values = [0u32; 4];
        let mut pad = 0u32;
        for (offset, &byte) in quad.iter().enumerate() {
            values[offset] = match byte {
                b'=' if last && offset >= 2 => {
                    pad += 1;
                    0
                }
                _ => decode_symbol(byte)?,
            };
        }
        let n = (values[0] << 18) | (values[1] << 12) | (values[2] << 6) | values[3];
        out.push((n >> 16) as u8);
        if pad < 2 {
            out.push((n >> 8) as u8);
        }
        if pad < 1 {
            out.push(n as u8);
        }
    }
    Ok(out)
}

fn decode_symbol(byte: u8) -> Result<u32> {
    match byte {
        b'A'..=b'Z' => Ok(u32::from(byte - b'A')),
        b'a'..=b'z' => Ok(u32::from(byte - b'a') + 26),
        b'0'..=b'9' => Ok(u32::from(byte - b'0') + 52),
        b'+' => Ok(62),
        b'/' => Ok(63),
        other => bail!("invalid base64 character {:?}", char::from(other)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn deadline() -> Instant {
        Instant::now() + Duration::from_secs(10)
    }

    fn run_wat(source: &str, stdin: &str, options: Value) -> Result<Value> {
        let bytes = wat::parse_str(source).expect("wat should compile");
        let module = base64_encode(&bytes);
        run(&module, stdin, &options.to_string(), deadline())
    }

    const WRITE: &str = r#"
        (module
          (import "wasi_snapshot_preview1" "fd_write"
            (func $fd_write (param i32 i32 i32 i32) (result i32)))
          (memory (export "memory") 1)
          (data (i32.const 16) "hello wasm")
          (func (export "_start")
            (i32.store (i32.const 0) (i32.const 16))
            (i32.store (i32.const 4) (i32.const 10))
            (i32.store (i32.const 8) (i32.const 0))
            (drop (call $fd_write (i32.const 1) (i32.const 0) (i32.const 1) (i32.const 8))))
        )
    "#;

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

    #[test]
    fn base64_round_trips_known_values() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"hello wasm"), "aGVsbG8gd2FzbQ==");
        for sample in [&b""[..], b"a", b"ab", b"abc", b"\x00\xff\x10"] {
            assert_eq!(base64_decode(&base64_encode(sample)).unwrap(), sample);
        }
    }

    #[test]
    fn base64_rejects_bad_input() {
        assert!(base64_decode("abc").is_err());
        assert!(base64_decode("!!!!").is_err());
        assert!(base64_decode("Zg==Zg==").is_err());
    }

    #[test]
    fn writes_to_stdout() {
        let out = run_wat(WRITE, "", json!({})).unwrap();
        assert_eq!(out["stdout"], "hello wasm");
        assert_eq!(out["stdout_len"], 10);
        assert_eq!(out["exit_code"], 0);
    }

    #[test]
    fn echoes_stdin() {
        let out = run_wat(ECHO, "ping", json!({})).unwrap();
        assert_eq!(out["stdout"], "ping");
        assert_eq!(out["stderr"], "");
    }

    #[test]
    fn decodes_base64_stdin_and_encodes_base64_stdout() {
        let out = run_wat(
            ECHO,
            &base64_encode(b"pong"),
            json!({"stdin_base64": true, "output": "base64"}),
        )
        .unwrap();
        assert_eq!(out["stdout"], base64_encode(b"pong"));
        assert_eq!(out["stdout_len"], 4);
    }

    #[test]
    fn reports_proc_exit_status() {
        let out = run_wat(PROC_EXIT, "", json!({})).unwrap();
        assert_eq!(out["exit_code"], 3);
    }

    #[test]
    fn exhausts_fuel_for_infinite_loop() {
        let err = run_wat(
            r#"(module (func (export "_start") (loop $l (br $l))))"#,
            "",
            json!({"fuel": 10_000}),
        )
        .unwrap_err();
        assert!(err.to_string().contains("wasm trapped"), "{err}");
    }

    #[test]
    fn rejects_oversized_memory() {
        let err = run_wat(
            r#"(module (memory (export "memory") 2000) (func (export "_start")))"#,
            "",
            json!({"memory_limit": 1024 * 1024}),
        )
        .unwrap_err();
        assert!(
            err.to_string().contains("wasm") || err.to_string().contains("memory"),
            "{err}"
        );
    }

    #[test]
    fn capped_buffer_enforces_limit() {
        let mut buffer = CappedBuffer::new(4);
        assert!(buffer.write(b"abc").is_ok());
        assert!(buffer.write(b"de").is_err());
        assert!(buffer.overflowed);
        assert_eq!(buffer.bytes, b"abc");
    }

    #[test]
    fn rejects_unknown_output_encoding() {
        let module = base64_encode(&wat::parse_str(WRITE).unwrap());
        let err = run(&module, "", r#"{"output":"hex"}"#, deadline()).unwrap_err();
        assert!(err.to_string().contains("unknown output encoding"));
    }
}
