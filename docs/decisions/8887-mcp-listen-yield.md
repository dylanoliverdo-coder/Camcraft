## #8887 - Queue the waiting MCP client before the session cap

**What was decided.** The test
`a_tokenless_live_session_yields_to_a_waiting_client_after_max_session`
connects its second client on the test thread, before `serve_client`.
The keepalive writes stay. `idle` stays 120 ms and `max_session` stays
100 ms. The session must still end `Expired`, and the waiting client
must still be handed to `accept_loop`. The production limits are not
changed.

**Why.** On `main` `0cc79e273b` the test ends
`Idle(122.016625ms)`. The cap that `expired_age` uses is
`max(idle, max_session)`, so 120 ms. The old sender connected the
second client at loop index 8, after about eight sleeps of 20 ms, which
is after that cap. When those writes have not reset `active`,
`read_wait` returns `Idle` and `accept` finds nobody. A blank line does
reset `active` when it arrives, so the failure is the test thread's
timing, not the 5 min production idle or the 30 min production cap.

**Dropped.** A longer idle or `max_session`: that would make the test
weaker. Skipping the test, or accepting `Idle`: the issue asks for
`Expired` on macOS, including on a busy host. A change to the server's
preference for `Expired` when a client is already waiting: that path
already exists and is what this test holds.

**Cost to change later.** A test that must connect during the session,
not before it, has to drive both sockets from the test thread, still
inside the same 120 ms and 100 ms limits.
