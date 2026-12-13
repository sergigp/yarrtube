## ADDED Requirements

### Requirement: Home Insights Coverage
The suite SHALL verify the "Home insights" flow: after the home visit of "Home Recommendations Coverage", the Settings section "Home insights" loads the metrics from the daemon and, with fewer than 5 visits recorded, explains that there is not enough data yet with the visit count.

#### Scenario: One visit recorded
- **WHEN** after opening the home and playing its first "New for you" card, a test opens "Home insights" from Settings
- **THEN** the section reads "Not enough data yet: the home had 1 visit in the last 8 weeks. Hit rates show from 5 visits."
