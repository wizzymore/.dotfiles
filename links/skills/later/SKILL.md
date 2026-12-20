---
name: later
description: Queue a message that waits until Claude's current turn has fully ended, instead of steering the work in progress. Type /later <message> while Claude is working.
disable-model-invocation: true
---

The user queued this message with /later while you were working, so it reached you only after your previous turn ended. Treat it as their next message and answer it as a new request:

$ARGUMENTS
