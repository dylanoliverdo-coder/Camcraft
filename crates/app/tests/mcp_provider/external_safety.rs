//! #5179: an external server starts only when its program is the file that
//! the person trusted and the chat turn permits it; each request checks the
//! turn again, and a tool runs without a question only where the entry
//! permits it. "The stand-in saw no call" reads its `seen` file after the
//! refusal, which comes before anything is sent: no test waits.

use super::stub::Bench;
use super::{GO, LOCAL, patient, trusted};
use camcraft_app::mcp::external_client::{ClientError, ExternalClient, Reach};
use camcraft_app::prefs::ExternalMcpServer;
use serde_json::json;

const READ_ONLY: Reach = Reach { read_only: true, ..LOCAL };
const OFFLINE: Reach = Reach { offline_only: true, ..LOCAL };
const CLOUD: Reach = Reach { cloud_model: true, ..LOCAL };

fn refused<T>(result: Result<T, ClientError>) -> bool {
    matches!(result, Err(ClientError::Refused(_)))
}

/// How many `tools/call` requests the stand-in read.
fn calls(bench: &Bench) -> usize {
    bench.read("seen").lines().filter(|l| l.contains("\"tools/call\"")).count()
}

#[test]
fn a_program_without_a_trusted_hash_is_never_started() {
    let bench = Bench::new("untrusted");
    let entry = ExternalMcpServer { trusted_hash: None, ..bench.server("ok") };
    assert!(refused(ExternalClient::connect(&entry, &LOCAL, patient(), &GO)));
    assert!(!bench.started(), "nothing ran");
}

#[test]
fn a_program_whose_hash_differs_is_never_started() {
    let bench = Bench::new("otherhash");
    let entry = ExternalMcpServer { trusted_hash: Some("0".repeat(64)), ..bench.server("ok") };
    let Err(ClientError::Refused(why)) = ExternalClient::connect(&entry, &LOCAL, patient(), &GO) else {
        panic!("a program that is not the trusted one is refused");
    };
    assert!(why.contains("SHA-256"), "{why}");
    assert!(!bench.started(), "nothing ran");
}

/// A relative path that names `/bin/sh` from the working folder: today's
/// spawn would start it. It depends on that folder, so it is refused.
#[test]
fn a_relative_command_is_refused() {
    let bench = Bench::new("relative");
    let here = std::env::current_dir().expect("a working folder");
    let up = "../".repeat(here.components().count().saturating_sub(1));
    let relative = format!("./{up}bin/sh");
    assert!(std::path::Path::new(&relative).is_file(), "{relative} names /bin/sh");
    let entry = ExternalMcpServer { command: relative, trusted_hash: trusted("/bin/sh"), ..bench.server("ok") };
    let Err(ClientError::Refused(why)) = ExternalClient::connect(&entry, &LOCAL, patient(), &GO) else {
        panic!("a relative command is refused");
    };
    assert!(why.contains("relative path"), "{why}");
    assert!(!bench.started(), "nothing ran");
}

#[test]
fn cloud_data_needs_the_switch() {
    let bench = Bench::new("cloud");
    assert!(refused(ExternalClient::connect(&bench.server("ok"), &CLOUD, patient(), &GO)));
    assert!(!bench.started(), "nothing ran");
    let allowed = ExternalMcpServer { allow_cloud_data: true, ..bench.server("ok") };
    assert!(ExternalClient::connect(&allowed, &CLOUD, patient(), &GO).is_ok(), "the switch lets it run");
}

#[test]
fn read_only_and_offline_chat_modes_refuse_external_servers() {
    let bench = Bench::new("modes");
    let allowed = ExternalMcpServer { allow_cloud_data: true, allow_read_only_auto: true, ..bench.server("ok") };
    for reach in [READ_ONLY, OFFLINE] {
        assert!(refused(ExternalClient::connect(&allowed, &reach, patient(), &GO)), "{reach:?}");
    }
    assert!(!bench.started(), "nothing ran");
}

#[test]
fn each_call_obeys_the_turn_it_is_made_in() {
    let bench = Bench::new("turns");
    let mut client = bench.listed("ok", patient());
    for reach in [READ_ONLY, OFFLINE, CLOUD] {
        assert!(refused(client.call_tool("solidcraft__echo", &json!({}), &reach, true, &GO)), "{reach:?}");
    }
    assert!(refused(client.list_tools(&READ_ONLY, &GO)), "a listing too");
    assert_eq!(calls(&bench), 0, "{}", bench.read("seen"));
    let answer = client.call_tool("solidcraft__echo", &json!({}), &LOCAL, true, &GO).expect("the session goes on");
    assert_eq!(answer["content"][0]["text"], "fresh");
}

#[test]
fn a_tool_call_needs_a_question_unless_read_only_auto() {
    let bench = Bench::new("asked");
    let mut client = bench.listed("ok", patient());
    assert!(client.asks_first("solidcraft__echo"), "the entry does not permit it");
    assert!(refused(client.call_tool("solidcraft__echo", &json!({}), &LOCAL, false, &GO)));
    assert_eq!(calls(&bench), 0, "{}", bench.read("seen"));
    drop(client);

    let auto = ExternalMcpServer { allow_read_only_auto: true, ..bench.server("ok") };
    let mut client = ExternalClient::connect(&auto, &LOCAL, patient(), &GO).expect("handshake");
    client.list_tools(&LOCAL, &GO).expect("tools/list");
    assert!(!client.asks_first("solidcraft__echo"), "marked read-only");
    assert!(client.asks_first("solidcraft__undo"), "not marked read-only");
    assert!(client.asks_first("solidcraft__none"), "an unknown name asks");
    let answer = client.call_tool("solidcraft__echo", &json!({}), &LOCAL, false, &GO).expect("runs without a question");
    assert_eq!(answer["content"][0]["text"], "fresh");
    assert!(refused(client.call_tool("solidcraft__undo", &json!({}), &LOCAL, false, &GO)));
    assert_eq!(calls(&bench), 1, "only the read-only call: {}", bench.read("seen"));
}
