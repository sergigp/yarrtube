## ADDED Requirements

### Requirement: Home Mood Rows Coverage
The suite SHALL verify the mood rows flow against the Ollama stub, which answers a tagging call with `listen` for every video and a topic from its title: with AI on, the videos of a channel get tagged, the home shows "🎧 Just listen" right after "New for you" with "Good for listening" cards, and no "Quick watches".

#### Scenario: Tagged channel on the home
- **WHEN** a test turns AI on with the Ollama stub, adds a channel with at least 3 fixture videos, waits until they are tagged and opens the home
- **THEN** a "🎧 Just listen" section shows the channel's videos with "Good for listening", and no "Quick watches" section is shown
