//! The MCP stdio loop on raw bytes: a line that is not UTF-8 or that is
//! longer than the limit is a parse error, and the session reads on.
//! Moved out of `mcp.rs` to keep that file from growing.
//! Provenance: JSON-RPC 2.0 error codes; our own line law.

use camcraft_app::mcp;
use serde_json::{Value, json};

fn serve_bytes(input: &[u8]) -> Vec<Value> {
    let mut out = Vec::new();
    mcp::serve(std::io::Cursor::new(input.to_vec()), &mut out).expect("serve");
    let text = String::from_utf8(out).expect("utf8");
    text.lines().map(|l| serde_json::from_str(l).expect("one JSON object per line")).collect()
}

const PING: &[u8] = b"{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"ping\"}\n";

#[test]
fn a_non_utf8_line_is_a_parse_error_and_the_session_reads_on() {
    let mut input = b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\",\"x\":\"\xff\xfe\"}\n".to_vec();
    input.extend_from_slice(PING);
    let lines = serve_bytes(&input);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[0]["error"]["code"], json!(-32700));
    assert_eq!(lines[1]["id"], json!(7));
    assert_eq!(lines[1]["result"], json!({}));
}

#[test]
fn an_oversized_line_is_a_parse_error_and_is_skipped() {
    let mut input = vec![b'x'; mcp::MAX_LINE_BYTES + 4096];
    input.push(b'\n');
    input.extend_from_slice(PING);
    let lines = serve_bytes(&input);
    assert_eq!(lines.len(), 2, "one answer for the long line, one for the ping");
    assert_eq!(lines[0]["error"]["code"], json!(-32700));
    assert!(lines[0]["error"]["message"].as_str().is_some_and(|m| m.contains("longer than")), "{}", lines[0]);
    assert_eq!(lines[1]["id"], json!(7));
}
