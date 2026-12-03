---
description: Triage yarrtube's warnings and errors from the last 24h (or a given window) and classify which need action
argument-hint: "[window, e.g. 24h (default), 6h, 3d]"
---

Read yarrtube's logs on the NAS, group the warnings and errors, and say which ones need action. Read-only: don't change code, the NAS or the container.

## Process

### 1. Fetch the logs
- Window: `$ARGUMENTS` if given (`<N>s|m|h|d`), else `24h`.
- Use the `yarrlogs` shell function (in `~/.zsh_functions`; run `source ~/.zsh_functions` first if it isn't defined). It reads the daily log files on the NAS over ssh.
- Warnings and errors: `yarrlogs --since <window> ' (WARN|ERROR) '`
- Context for a given entry (the lines around it, the task or video it's about): `yarrlogs --since <window> '<task_id or video_id>'`
- Overall health: `yarrlogs --since <window> 'daemon heartbeat' --tail 3`, and the counts of `task finished` and `event finished` lines.
- If there are no warnings or errors, say so with the heartbeat summary and stop.

### 2. Group them
- Strip timestamps and ids (`task_id`, `video_id`, `event_id`, `run_at`, durations, token counts) to get a signature per message, and group by signature + level + module.
- Per group: count, first and last time, a sample of affected ids, and one full example line.
- Link warnings and errors that belong to the same story (e.g. `task failed, retrying` → later `task finished` or `task failed permanently` for the same `task_id`; `recovering task left running` after a restart).

### 3. Understand each group
- Look up the message in the yarrtube code (`~/dev/personal/yarrtube`, `rg` the message text) to see what triggers it and what the app does next (retry, backoff, give up, dead-letter).
- For a retried task or event, check whether it later succeeded.
- Check the heartbeat for growing backlogs: dead-lettered tasks/events, videos failed for download/summary/categorization, `oldest due` wait.

### 4. Classify
Give each group one class:
- **Action needed**: data or work is lost or stuck and won't fix itself: permanent failures, dead letters, panics, a growing backlog, a config or infrastructure problem (Ollama/Plex/YouTube unreachable for long, disk, permissions), or a bug in the code.
- **Watch**: recovers on its own today but could become a problem if it grows or repeats (frequent retries that end up succeeding, model hitting limits now and then).
- **No action**: expected, handled noise (retries that succeeded, recovery after a deliberate restart/update, a video that's legitimately unavailable).

### 5. Report
- One-line verdict first (all good / N groups need action).
- A table per class, most severe first: level, message signature, count, time range, why it's in that class.
- For each **Action needed** group: probable cause (pointing at `file:line` in yarrtube when it's code), the affected ids, and the suggested fix or next step.
- Keep the noise short: one line per **No action** group.
