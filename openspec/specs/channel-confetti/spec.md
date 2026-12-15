# channel-confetti Specification

## Purpose
A cosmetic easter egg: opening the CodelyTV channel page in the web UI plays a short confetti animation over the page.

## Requirements

### Requirement: Confetti On The CodelyTV Channel Page
The web UI SHALL play a confetti animation over the content area of a channel's page (`/channels/:id`) every time that page is opened, when the channel's YouTube channel id is `UC9IKtxn9AIGelnYmwYr0Lxw` (CodelyTV). The channel SHALL be recognised by its YouTube channel id only, never by its name or handle.

#### Scenario: Opening the CodelyTV channel page
- **WHEN** the user opens the page of the channel whose YouTube channel id is `UC9IKtxn9AIGelnYmwYr0Lxw`
- **THEN** a confetti animation plays over the page's content area

#### Scenario: Reopening the CodelyTV channel page
- **WHEN** the user leaves the CodelyTV channel page for another page and opens it again
- **THEN** the confetti animation plays again

#### Scenario: Another channel's page
- **WHEN** the user opens the page of a channel with any other YouTube channel id, even one named or handled "CodelyTV"
- **THEN** no confetti animation is shown

### Requirement: Confetti Look
The confetti SHALL be drawn with CSS only, without a new npm dependency, as two "side cannons": about 90 pieces (squares, strips and a few dots) shot up from the left and right edges of the content area, each starting after a small random delay of up to about 220 ms, then falling with gravity while drifting, fluttering and fading out. The pieces SHALL use the colours `#3fa168`, `#5cc085`, `#f5c542`, `#4f8ff7`, `#f1f1f1`, `#e8743b` and `#c86bd9`.

#### Scenario: The burst
- **WHEN** the confetti starts
- **THEN** about 90 pieces in those colours leave from both side edges of the content area

### Requirement: Confetti Ends By Itself
The confetti SHALL disappear by itself about 3 seconds after it starts, leaving nothing of it on the page.

#### Scenario: After the animation
- **WHEN** about 3 seconds have passed since the CodelyTV channel page opened
- **THEN** the confetti is no longer on the page

### Requirement: Confetti Never Gets In The Way
While the confetti plays, the page SHALL stay fully usable: the confetti SHALL not intercept clicks or other pointer input, and SHALL be hidden from screen readers.

#### Scenario: Clicking through the confetti
- **WHEN** the user clicks a control of the CodelyTV channel page while the confetti plays
- **THEN** the control receives the click

#### Scenario: Screen readers
- **WHEN** a screen reader reads the CodelyTV channel page while the confetti plays
- **THEN** the confetti is not announced

### Requirement: Confetti Respects Reduced Motion
The web UI SHALL not show the confetti when the browser prefers reduced motion.

#### Scenario: Reduced motion preferred
- **WHEN** the browser prefers reduced motion and the user opens the CodelyTV channel page
- **THEN** no confetti is shown
