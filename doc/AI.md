# AI

AI is optional and off by default. With it on, yarrtube can:

- **Summarize videos**: a short summary on the video's page, in place of the
  YouTube description. A video is summarized from its subtitles once it's
  downloaded, so a video without subtitles gets no summary.
- **Categorize videos**: add each video to the categories it fits, from any
  channel or playlist. A video is judged from its summary, so this needs
  summaries on too, and only against categories with an **AI prompt**
  describing the videos they should hold. See
  [Categories](CATEGORIES.md#let-ai-fill-them).
- **Tag videos**: give each video a mood and up to 3 topics, for the home's
  mood rows and ranking. See [Tagging](#tagging).

## Setup

Pick a provider:

- **Ollama**: runs on your own machine. Free and private, but slow on small
  hardware.
- **Anthropic**: runs on Anthropic's servers, billed to your API key. Fast,
  and better answers, but each video costs a little.

### Ollama

1. Install [Ollama](https://ollama.com) on a machine yarrtube can reach.
2. Pull a model, e.g. `ollama pull qwen3:4b` (the model yarrtube's settings
   start with).
3. In **Settings → AI**, set the **Ollama URL**, e.g.
   `http://192.168.1.10:11434`.

### Anthropic

Set `YARRTUBE_ANTHROPIC_API_KEY` (see [Installation](INSTALLATION.md)). The
key is never stored, returned or logged.

### Turn it on

1. In **Settings → AI**, turn on **AI features** and pick the provider.
   **Test connection** checks it answers.
2. Turn on **Summaries** and/or **Categorization**, each with its own model.
   You can tune the prompts and other parameters in the advanced settings.
   **Tagging** is on already and needs neither.
3. On each channel or playlist (add or edit dialog), tick **Summarize
   videos** and/or **Categorize videos**.
4. For categorization, give each category an **AI prompt**: open the
   category's page and press **Edit category** (or **Edit settings** in its
   sidebar **⋮** menu). A category without one never gets AI videos.

<p align="center">
  <img src="ai_settings.jpeg" alt="The AI settings page" width="800"/>
</p>

A good prompt says what belongs and what doesn't:

<p align="center">
  <img src="category_dialog.jpeg" alt="A category's AI prompt in Edit category" width="800"/>
</p>

Everything runs in the background: look for _Summarizing …_,
_Categorizing …_ and _Tagging …_ in the Tasks page (**AI** tab).

## Tagging

One small call per video asks two things:

- **Mood**, one of `listen` (works with audio only), `focus` (needs your
  attention), `light` (casual) or `unsure`, which tags no mood.
- **Topics**, up to 3 short subjects (e.g. `world-championship`). Topics
  already in use are reused. They are never shown: they only rank videos.

The model is given the video's title, channel, duration, chapters,
description, genre, YouTube tags and summary (if it has one), the channel's
moods so far and the topics in use. The
[prompt](../prompts/tagging/v1.md) is not editable.

**Settings → AI → Tagging** turns it off (`tagging_enabled`) and picks the
model (`tagging_model`, or `anthropic_tagging_model`), Ollama's context
length (`tagging_context_length`, 8192 by default) or Anthropic's effort
(`anthropic_tagging_effort`).

A video is tagged once it is downloaded, if its source shows on the home and
it is unwatched or published in the past 90 days. When tagging becomes
available (AI or tagging turned on) and on every start, the videos still to
tag are queued at once; the log says how many:

```
tag backfill eligible=412 queued=400 already_tagged=12 skipped=0
```

What the home does with the tags: [Home](HOME.md#mood-rows).

## What to expect

From my own tests:

- **Ollama** with `qwen3` on a spare MacBook Air M2: summarizing and
  categorizing a 10–12 minute video took about 5 minutes, with some wrong
  categories.
- **Anthropic** with Haiku 5.5: a few seconds per video, and much more
  accurate. Summarizing and categorizing 400 videos cost under $2
  (November 2026).
- **Tagging**: about 1,500 input and 50 output tokens per video, one call per
  video, so tagging a library of N videos the first time costs N calls.

## Troubleshooting

- **No Anthropic option in Settings → AI**: yarrtube isn't reading
  `YARRTUBE_ANTHROPIC_API_KEY`. Check it's set on the container and restart
  it.
- **No summary**: check the video has subtitles, that its channel or
  playlist has **Summarize videos** ticked, and use **Test connection**.
- **Ollama errors**: check the **Ollama URL** is reachable from yarrtube and
  the model is pulled (`ollama list`).
- Still stuck? Look for failed _Summarizing …_ or _Categorizing …_ tasks in
  the Tasks page and for errors in the log.
