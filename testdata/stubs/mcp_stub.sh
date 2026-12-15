#!/bin/sh
# A stand-in stdio MCP server for crates/app/tests/mcp_provider/external_client.rs
# (#3812), written from the public MCP specification (2025-06-18).
# Use: mcp_stub.sh <mode> <folder>. It writes in the folder:
#   pid    its process id
#   env    its environment
#   seen   each line it was sent
# Modes: ok, oldversion, mute (no answer to initialize), hang (the first call
# gets no answer until the next one), crash (it ends on a call), flood (one
# endless line on a call), noise (a line that is not JSON on a call), stay (it
# does not end when its input closes).
mode=$1
dir=$2
echo $$ > "$dir/pid"
env > "$dir/env"
version=2025-06-18
if [ "$mode" = oldversion ]; then version=2024-11-05; fi
say() { printf '%s\n' "$1"; }
answer() { say "{\"jsonrpc\":\"2.0\",\"id\":$1,\"result\":$2}"; }
text() { answer "$1" "{\"content\":[{\"type\":\"text\",\"text\":\"$2\"}],\"isError\":false}"; }
held=
while IFS= read -r line; do
    printf '%s\n' "$line" >> "$dir/seen"
    id=${line#*\"id\":}
    id=${id%%[,\}]*}
    case "$line" in
    *'"method":"initialize"'*)
        if [ "$mode" != mute ]; then
            answer "$id" "{\"protocolVersion\":\"$version\",\"capabilities\":{\"tools\":{}},\"serverInfo\":{\"name\":\"stub\",\"version\":\"1\"}}"
        fi
        ;;
    *'"cursor":"page2"'*)
        answer "$id" '{"tools":[{"name":"bad name","inputSchema":{"type":"object"}},{"name":"undo","inputSchema":{"type":"object"}}]}'
        ;;
    *'"method":"tools/list"'*)
        say '{"jsonrpc":"2.0","method":"notifications/message","params":{}}'
        say '{"jsonrpc":"2.0","id":"ask-1","method":"ping"}'
        say '{"jsonrpc":"2.0","id":"ask-2","method":"roots/list"}'
        answer "$id" '{"tools":[{"name":"echo","description":"Echo.","annotations":{"readOnlyHint":true},"inputSchema":{"type":"object"}}],"nextCursor":"page2"}'
        ;;
    *'"method":"tools/call"'*)
        case "$mode" in
        hang)
            if [ -z "$held" ]; then held=$id; continue; fi
            text "$held" late
            text "$id" fresh
            ;;
        crash) exit 3 ;;
        # A fixed amount: a broken limit must not fill the memory.
        flood) head -c 4000000 /dev/zero | tr '\0' 'x'; exec sleep 600 ;;
        noise) say 'debug: not a message' ;;
        *) text "$id" fresh ;;
        esac
        ;;
    esac
done
if [ "$mode" = stay ]; then exec sleep 600; fi
