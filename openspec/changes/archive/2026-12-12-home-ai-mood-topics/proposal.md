## Why

The owner opens the home either to catch up ("New for you") or to find something that fits their mood: something to just listen to while walking the dogs, or something to focus on. Interest is also often about a topic within a channel (GothamChess's World Championship recaps, not his usual videos), which per-source affinity can't tell apart.

## What Changes

- New per-video AI step, **tagging**: one small LLM call per video (Ollama or Anthropic) answering `{ mood, topics }`. Mood is one of `listen`, `focus`, `light` (or `unsure`); up to 3 topics, normalized to lowercase kebab-case, the model given the most used topics to reuse. Stored with its model and author. Same status vocabulary, backoff, waiting for an unavailable provider and giving up as the other AI steps. Prompt in `prompts/tagging/v1.md`.
- Tagging runs only with AI on and a new `tagging_enabled` preference (default on), for downloaded videos of home sources (playlists excluded from home skipped), unwatched or published in the past 90 days. Scheduled by the video sync, never by the home.
- New `backfill_tags` task: queues the tagging of every eligible untagged video when tagging becomes available and at daemon start, logging its counts; shown in the Tasks view, as is the new `tag_video` task.
- New tagging settings: `anthropic_tagging_model` (default `claude-haiku-5-5`), `anthropic_tagging_effort` (default `low`), `tagging_model` (Ollama, default `qwen3:4b`) and `tagging_context_length` (default `8192`). A "Tagging" card on the AI settings page.
- **Per-topic affinity**: each (source, topic) pair gets a watched share (newest counting most). A video's affinity is its source's affinity moved by its most telling topic with at least 5 evaluated videos; the home's one ranking score uses it. Without topics, nothing changes.
- **Mood rows** on the home, right after "New for you": "🎧 Just listen" and "🧠 Focus", ranked by the home's ranking, each card with a reason. A video without its own mood falls back to its source's dominant mood. A row shows once it has at least 3 candidates with their own mood; while one shows, "More about <category>" and "Quick watches" are left out. New `home_show_moods` preference (default on). With AI or tagging off, the home is as before.
- `doc/AI.md` explains tagging, its cost per video and the backfill; `doc/HOME.md` the mood rows.

## Capabilities

### New Capabilities
- `video-tagging`: the tagging step, its inputs, answer, topic normalization and reuse, storage, when it runs, the backfill.
- `home-moods`: the "Just listen" and "Focus" rows: candidates, mood fallback, threshold, what they replace, reasons.

### Modified Capabilities
- `home-ranking`: the ranking score uses a video's topic-adjusted affinity; per-topic affinity.
- `video-listing`: the home response holds `listen` and `focus`; sections follow `home_show_moods`.
- `preferences`: `tagging_enabled`, the tagging model settings, `home_show_moods`.
- `video-retries`: tagging is one more per-video step.
- `task-scheduling`: a tagging lane; `backfill_tags` in the light lane.
- `home-signals`: impressions and plays accept the `listen` and `focus` rows.
- `ai-settings-ui`: the "Tagging" card.
- `web-ui`: home layout with mood rows, mood card reasons, the home sections switch, the Tasks view describing the new tasks.
- `e2e-tests`: mood rows coverage.

## Complexity

**Level:** high · a new AI step end to end (schema, task, lane, prompt, both providers), a ranking change and a new home composition, on both backend and web.

## Evidence

- Screenshot of the home on a phone-width viewport with "New for you", "🎧 Just listen" and "🧠 Focus" and no "Quick watches", from the e2e fixture data.
- Screenshot of the AI settings page with the "Tagging" card, Anthropic selected.
- Log excerpt of a `backfill_tags` run with its counts and a `tag_video` run with its model, tokens, mood and topics.
