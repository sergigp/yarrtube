## ADDED Requirements

### Requirement: Tagging Is A Per-Video Step
A video's tagging (see `video-tagging`) SHALL be a per-video step with the status vocabulary, backoff, giving up, waiting for an unavailable provider and "Retry A Video" of every other AI step. A video stored before tagging existed SHALL start with its tagging Pending.

#### Scenario: New video
- **WHEN** a video is added to a tracked channel
- **THEN** its tagging is Pending with no failed attempts

#### Scenario: Upgrade
- **WHEN** the daemon is upgraded with 300 videos stored
- **THEN** each of them has its tagging Pending

#### Scenario: Retrying a failed tagging
- **WHEN** a video's tagging is Failed and a client retries the video
- **THEN** its tagging is Pending with no failed attempts
