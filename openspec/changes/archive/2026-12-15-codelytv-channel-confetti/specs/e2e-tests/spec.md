## ADDED Requirements

### Requirement: Channel Confetti Coverage
The suite SHALL verify the confetti easter egg in a real browser: the fake YouTube's catalogue holds a channel whose YouTube channel id is CodelyTV's (`UC9IKtxn9AIGelnYmwYr0Lxw`); opening its page shows the confetti, a control of the page can be clicked while it plays, the confetti is gone within a few seconds, and it plays again when the page is reopened.

#### Scenario: Confetti on the CodelyTV channel page
- **WHEN** a test adds the fake CodelyTV channel and opens its page
- **THEN** the confetti shows, a control of the page receives a click while it plays, and the confetti is gone within a few seconds
- **WHEN** the test opens another page and then the CodelyTV channel page again
- **THEN** the confetti shows again
