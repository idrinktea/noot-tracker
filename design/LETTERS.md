# Letters: automation from the rows of a pattern

A design, with five mockups (G01 to G05 in [mockups/index.html](mockups/index.html#g01)). Steps 1 to 6 of section 8 are built, in version 0.0.6. Section 10 says where the build is not as this text first had it.

## 1. What was asked

On 2026-12-27:

> Next up to consider is automation tracks that can be added to patterns. Please consider deeply all of the ramifications, as there are going to be a lot of corner cases. Basically, I'd like to have tracks assigned project-wide to each letter of the alphabet, and can be added to any pattern, displayed as volume is currently - hex values from 00 to FF. Volume should be a specially assigned to 'V' (non-removably). Each letter can be associated with any number of controllers, the following will be configurable per association: min value, max value, gradient curve, inverse switch (if set, 00 will trigger max) - switches/buttons and anything with nominal values (e.g. reverb type) will be able to assign values individually (with one being the default for values not assigned). There should be a way of assigning ordered priorities per assigned pattern owner, however song-level automation tracks will always take precedence, and if these are currently playing, the track will be greyed out in the interface. There should be a way of switching on recording into song-level automation tracks when recording from the song editor (both timeline and launcher views). Please spend some time considering how all this would work - would we want another editor window for configuring this? Produce a design with mockups.

Four questions were answered on the same day:

| Question | Answer |
|---|---|
| With the switch for song-level tracks off, what does a recording do with a knob that is turned? | Nothing. |
| What happens to the parameter columns of a pattern? | Letters replace them. |
| How is the order of priority set? | An order for each letter. |
| What range does the volume have? | 00 to FF. |

Later on the same day, after the first form of this design:

> Can you remove the requirement that 'V' is volume, as it doesn't make sense because volume is per track, but the letters are per-pattern. Keep the change that the maximum volume will be FF, and rename the volume column to 'vol' instead of 'V'. Past that, the defaults on the choices are fine. Can you also add a shift-click option in the assignation in the module editor (mockup G04) that will clear the letter before adding

So V is a letter like the others, the volume stays a column of each track, and a click with Shift in the menu of a knob clears the letter first. Section 9 has what was decided.

"Controllers" in the request is read as the settings of modules: the knobs, switches and buttons of a module. The reverb type of the request is such a setting. The controllers of the controller editor are another thing, and this design does not change them.

## 2. What is there today

This is what the code does now. The design builds on it.

- **The volume column.** Each track of a pattern has one. A cell is the volume of the note, 00 to 7F. The manual says "00 to FF": that is a fault of the manual.
- **Parameter columns.** A pattern can have columns after its tracks, each for one setting of one module. A cell is 00 to FF across the travel of the knob. The setting stays there until something else sets it. The cells of a pattern and of all its variations are the same.
- **Lines.** A pattern can have lines drawn by hand for settings of its own module.
- **Automation tracks.** A line across the whole song for one setting. It works where the song plays, and not while patterns play by themselves.
- **Controllers.** A knob of the controller editor takes a setting along a "way": from a value to a value, with a curve (Linear, Exp, Log, S). The value goes along the travel of the knob of the setting, so a frequency moves by ratio.
- **Who has a setting.** In each short piece of sound the engine takes, in this order: what the user changed in the project, what the controllers set, what the automation tracks say, what the lines and parameter columns of the playing patterns say. A later one overwrites an earlier one. What the modulators give is added on top. So a cell of a parameter column wins for a moment today, and the automation track takes the setting back in the next piece.
- **Recording in the song editor.** A knob that is turned by hand becomes an automation track of its setting, always.

## 3. Words

| Word | Meaning |
|---|---|
| **Letter** | One of A to Z, for the whole project. It has a name and a list of the settings that it moves. |
| **Assignment** | One setting of one module in the list of a letter, with how the letter moves it. |
| **Letter column** | The column of a letter in a pattern. A cell is 00 to FF. This is the "automation track of a pattern" of the request. |
| **Owner** | The module or the group whose part a pattern is in. |
| **Automation track** | As before: the line across the song for one setting. The request calls it a song-level automation track. |

"Track" stays the word for a voice of a pattern, and "automation track" for the line in the song. So the new thing has a word of its own. If you want another word, it is one search and replace.

## 4. The design

### 4.1 Letters

- A project has 26 letters, A to Z. All of them are free: no letter has a fixed meaning. The volume of a note is not a letter (4.4).
- A letter has a **name** (it can be empty), any number of **assignments**, and an **order of owners** (4.5).
- A letter with no assignment moves nothing. Its columns keep their cells.
- A letter belongs to the project. It is saved with it, and every change to it can be undone.
- **To clear a letter** is to take every setting out of it, and its name. Its columns stay in their patterns with their cells, and its order of owners stays. A cleared letter moves nothing until it gets a setting.

### 4.2 Assignments

An assignment is for one setting of one module. A letter has a setting once at the most. A setting can be in more than one letter.

**A setting with a knob** has four things to set:

| Thing | Meaning | At first |
|---|---|---|
| Min | Where the setting is at 00, in its own unit | The bottom of the range |
| Max | Where the setting is at FF | The top of the range |
| Curve | Linear, Exp, Log or S: the four of the controller editor | Linear |
| Inverse | Off or on. On: 00 gives max and FF gives min | Off |

- The value goes along the travel of the knob of the setting, between min and max. So a cutoff from 200 Hz to 4 kHz is at 900 Hz for the cell 80, and not at 2.1 kHz.
- With inverse on, a cell does what its mirror does with inverse off: 00 does what FF did, 01 what FE did.
- Min is never above max. To turn the direction round, use inverse.
- A setting with whole steps (a number of voices) takes the nearest step.

**A setting with positions** (a switch, a button, a list such as the reverb type) has a table and no range:

- The table has a row for each position. A row holds the cell values that choose the position: single values (`02`) and stretches (`40-7F`).
- One position is the **default**. It takes every value that no row holds.
- A value is in one row at the most. A value that is typed into a second row leaves the first, and the status line says so.
- At first a switch with two positions has `00` for the first position, and the second is the default. So `00` is off and every other value is on. A setting with more positions has `00`, `01`, `02` and so on, and the first position is the default.
- A button that is held (the "Cut/fx" of the effects loop, the beat repeat) stays pressed until a cell lets it go.

**What cannot be assigned:**

- A setting whose time counts in beats, for as long as it does. An automation track has the same rule.
- The volume and pan of the mixer, the settings of a link, the tempo and the controllers of the controller editor. They are not settings of a module. They can come later.

### 4.3 Letter columns

- A pattern has one column for a letter at the most. The columns come after the tracks, in the order of the alphabet. So a letter is in the same place in every pattern.
- The heading of a column is the letter, and under it the name of the letter. With no name it is the name of the first setting, and "+2" if the letter moves two more.
- A cell holds two digits, 00 to FF. It is typed, dragged up and down, filled between two rows (Ctrl+I), copied and pasted as a volume is. The full stop empties it.
- An empty cell changes nothing. The letter holds its last value (4.8).
- The status line says what a typed value does: "A is 80: Bass cutoff 900 Hz, Bass resonance 43 %, Filter cutoff 2.5 kHz".
- A column is added in the panel of the pattern, or from the menu of a knob (section 5). It is taken away in the panel. Its cells go with it, and undo brings them back.
- The column belongs to the pattern and to all its variations, as the number of tracks does. In the first build the cells are the same in all of them too, as the cells of a parameter column are today. Cells that a variation can overwrite are a later step (section 8).
- These patterns have no letter columns: the pattern of a modulator that is drawn as lines, and a pattern of recorded controller moves.

### 4.4 The volume column

- The volume is not a letter. A letter column is one for a pattern. The volume is one for each track: it is the volume of the note in its row. So it stays a column of each track, with the heading "VOL".
- **It goes from 00 to FF**, as a letter column does. Until now it went to 7F.
- An old project is converted when it is opened: 7F becomes FF, 40 becomes 81, 00 stays 00.
- A key of a MIDI keyboard is recorded with twice its velocity, and a MIDI file is written with half the volume.
- The retrigger effect changes the volume by shares of the full volume, as before.
- It is never grey. No automation track and no order of owners has to do with it.

### 4.5 Who has a letter: the order of owners

Two patterns that play at the same time can both have a column of one letter. One of them has the letter, and only one.

- Each letter has an **order of owners**. An owner comes into the order, at its end, when one of its patterns first gets a column of the letter. It leaves the order when its last column of the letter is taken away.
- The order is set in the editor of the letter (G02), with the buttons "up" and "down" beside each owner.
- While more than one pattern with a column of the letter plays, the pattern whose owner is highest in the order has the letter. The cells of the others do nothing for that time.
- The pattern that does not have the letter is drawn with the column grey, and its heading says who has it: "Bass has A now".
- When the higher pattern ends, the lower column has the letter from its next cell on. The setting does not jump back.
- "Plays" means: a block of the pattern is under the play line of the song, or its slot runs in the launcher, or it is the pattern that its part plays in pattern mode.
- Mute and solo silence sound. They do not stop cells: a pattern that plays, plays its letter cells.

### 4.6 Who has a setting

The highest that applies has the setting:

| | Who | When |
|---|---|---|
| 1 | The automation track of the setting | While the song plays: in the timeline, in the launcher and in a render |
| 2 | A line that is drawn in a pattern for the setting | While that pattern plays |
| 3 | The letters | From each cell that is played until the next thing that sets the setting |
| 4 | A hand on the knob, a controller, the MIDI hardware | From the move until the next cell |

- The modulators are not in this list. What they give is added on top of the setting, whoever has it.
- **Two letters with the same setting:** the cell that is played last has it. In the same row, the letter that is nearer to A.
- A hand on a knob that a letter moves: the knob stays under the hand until the next cell of the letter. Pointing at the knob says which letters move it.

For the engine this is one change of order: the automation tracks are written after the patterns, not before them.

### 4.7 Grey

A column is grey when its cells do nothing. The cells can still be typed.

| What is seen | Why |
|---|---|
| The whole column grey, a small "song" mark in the heading | The play mode is Song, and every setting of the letter has an automation track |
| The column as usual, a small half mark in the heading | Some settings of the letter have an automation track, and some do not. The panel says which |
| The whole column grey while it plays, the name of an owner in the heading | A pattern of an owner that is higher in the order has the letter now |
| The letter in the heading struck through | The letter has no assignment |

- An automation track is a line across the whole song. It is level before its first corner and after its last. So it has its setting for the whole song, and the column is grey in every row.
- The grey of the first two rows goes by the play mode in the top bar. In Song mode it shows before play is pressed. In Pattern mode the automation tracks do nothing, and nothing is grey because of them.

### 4.8 Start, hold, jump and stop

- **Hold.** A value holds until the next cell of the letter is played, in any pattern that has the letter then. When a pattern goes round, the value of its last cell holds into the next time round.
- **Start.** When play starts, every setting that a letter moved goes back to where its knob stands. Then, in each pattern that plays, each letter column gives the last value above the place where play starts. This is also so when the song jumps: to the start of its loop, or to a place that is clicked.
- **Stop.** Nothing changes at stop. The sound that rings out is not disturbed.
- So the song from its start sounds the same each time, and the same as a render. Today a parameter column leaves a setting where its last cell put it, also for the next start. That changes with this design.
- **A limit of the first build:** only the patterns that play at the place of the start are looked at. A value that an earlier pattern set, and that held into this place when the song played through, is not there when play starts here. Section 8 has the step that closes this gap for the timeline.

### 4.9 Recording

- **In the song editor** (the timeline and the launcher) the tools get a switch: **"Knobs to automation tracks"**.
  - **On:** a knob that is turned by hand during a recording becomes an automation track of its setting, as today.
  - **Off:** nothing of the turn is kept. The knob stays where the hand put it.
  - It is off in a new project and in an old one. The choice is kept with the project. Reason: an automation track now takes its setting from every letter for the whole song, so it must not be made by accident.
  - With the switch off, a recording from the launcher clears the blocks of the song and keeps the automation tracks. The question before it says so. With the switch on it clears both, as today.
  - A setting that has an automation track already: with the switch off the track keeps the setting during the recording.
- The moves of controllers, the notes of the keys and sound in are recorded as before.
- **In pattern mode** record writes notes, as today. A later step (section 8) can write a knob into the column of its letter.

### 4.10 Old projects

The save format gets a new number. When an older project is opened:

- Each setting that has a parameter column gets a letter: A, B, C and so on. The patterns are gone through in their order, and the columns of each in theirs. The assignment has the full range, Linear, not inverse. So every cell does what it did.
- A switch gets a table that gives each position the stretch of values that chose it before.
- The owners are put in the order of each letter in the order of the lanes of the song.
- If a project has parameter columns for more than 26 settings, the first 26 get letters. The other columns stay as they are, with a mark, and play as before. They can be changed and taken away. No new one can be made.
- The volumes are doubled (4.4).
- The switch of 4.9 is off.
- The columns of recorded controller moves stay as they are.

## 5. The screens

**Would we want another editor window? Yes: a tab of its own, "Letters" (G02).** The reasons:

- A letter belongs to the project, not to one pattern. Its home must not be inside the panel of one pattern.
- The table of a switch, the order of owners and the list of the patterns that use a letter need room.
- All 26 letters are seen at once: which are free, what each moves, where it is used.

The tab is only needed for the fine work. Two short ways do the common things with no visit to it:

- **The menu of a knob** has a row "Letter". It shows the letters as a small grid. A click on a letter gives the setting to that letter, with the full range. A second click takes it away. The first free letter is marked (G04).
  - **A click with Shift clears the letter first.** Its other settings and its name go, and it then moves only this setting, with the full range. Its columns stay, so the cells that are in the patterns now move this setting. The status line says how many settings went and how many patterns have a column of the letter. It is one step to undo.
- **The panel of the pattern** has the letters as a row of buttons, in the place of "PARAMETER COLUMNS". A click on a letter gives the pattern a column of it, or takes the column away. For the letter at the cursor the panel says what it moves and who has it, and "Edit letter" goes to the tab (G01).

| Mockup | Shows |
|---|---|
| [G01](mockups/index.html#g01) | The pattern editor with letter columns: the headings, the grey states, the letters in the panel, the status line |
| [G02](mockups/index.html#g02) | The Letters tab: the 26 letters, the assignments of one with range and table, the slider to try it, the order of owners |
| [G03](mockups/index.html#g03) | The other way, with no new tab: the whole editor of a letter in the panel of the pattern editor. Not chosen |
| [G04](mockups/index.html#g04) | The menu of a knob with the grid of letters, the click with Shift, and the letters marked on the knobs of a module |
| [G05](mockups/index.html#g05) | The song editor: the switch "Knobs to automation tracks", and an automation track that takes a setting from a letter |

**G02 against G03.** G03 needs no new tab and keeps the column in view while its range is set. It is narrow: the table of a switch and the order of owners are long lists there, a letter can only be reached through a pattern that has its column, and there is no overview. The user chose G02 on 2026-12-27. The slider "Try" in G02 moves the settings of the letter by hand, so a range can be set by ear while the pattern plays.

**What else changes on the screens:**

- The volume column keeps its heading "VOL". Its cells go to FF.
- "Clear the letter" on the Letters tab does what 4.1 says.
- A knob of a module that is in a letter has the letter beside its name.
- "PARAMETER COLUMNS" in the panel of a pattern becomes "LETTERS".
- The head of an automation track in the song editor names the letters that it takes its setting from.

## 6. Corner cases

**Letters and assignments**

| Case | What happens |
|---|---|
| A module is deleted | Its assignments go with it. Undo brings them back. If it was an owner, it leaves the orders |
| A setting is in two letters | Both move it. The cell that is played last has it. In the same row: the letter nearer to A |
| The same setting twice in one letter | Not possible: the menu shows that the letter has it |
| A letter with no assignment | Its heading is struck through. Its cells are kept and do nothing |
| A setting starts to count in beats after it was assigned | Its assignment is struck through and does nothing until the setting counts in milliseconds again |
| A plugin that is not found | Its assignments are kept, and drawn as missing |
| A module is swapped for another version of itself | Its assignments follow its settings, as controllers and automation tracks do |
| A module is copied | The copy is in no letter. A letter must not move twice as much without a word |
| A module is frozen | It plays its recorded sound. A letter that moves one of its settings cannot be changed until the module is unfrozen, and the cells of the columns of that letter cannot be. The status line says so. The name of the letter can be changed |
| A module is bypassed or muted | Its settings are still moved |
| The range of a setting is smaller in a newer program | Min and max are brought inside the range when the project is opened |
| A switch has fewer positions in a newer program | The values of a position that is gone go to the default |
| Min and max are the same | Allowed. Every cell then sets that one value |
| All 26 letters are in use | The menu of a knob says so. The setting can still join a letter that is in use |
| A click with Shift on a letter that has this setting and others | The letter is cleared and gets the setting again, with the full range. The range that it had is gone. Undo brings it back |
| A click with Shift on a free letter | It does what a click does |
| A letter that has columns with cells is cleared | The cells stay. They move nothing until the letter has a setting, and then they move that setting |
| The letter C and the effect C (cut) | They never meet. An effect letter is typed into a cell of an FX column. A letter column has its letter in its heading only |

**Columns and cells**

| Case | What happens |
|---|---|
| The rows to the beat are made coarser | The warning counts the letter cells that move or are lost, as it counts notes |
| Stretch and squash, insert and delete of rows | The cells move with their rows |
| Swing | A cell is as late as its row |
| The delay column and the delay effect | They move a note inside its row. A letter cell stays at the start of the row |
| Chance, condition, retrigger | They are for notes. A letter cell is always played, once |
| A block that is shorter than its pattern | The cells after the end of the block are not played |
| A block that is trimmed at its start, or cut in two | The column first gives the last value above the place where the block starts (4.8) |
| A pattern that is fitted to the song (3 against 4) | A cell is played when its row is |
| A cell is pasted from a volume column into a letter column | It is the same number. Both go from 00 to FF |
| The column of a letter in a variation | The pattern and its variations have the same cells in the first build |
| The piano roll | It does not show letter columns. They are edited in the tracker view |

**Who has what**

| Case | What happens |
|---|---|
| Two patterns with the same letter play at once | The order of owners of the letter decides (4.5) |
| The higher pattern ends while the lower plays on | The lower has the letter from its next cell. No value is given back |
| An automation track has one of three settings of a letter | The letter moves the other two. The heading has the half mark |
| A knob is recorded as an automation track in bar 40 only | The track has the setting for the whole song. The letter no longer moves it while the song plays |
| A pattern has a line and a letter for the same setting | The line has the setting while the pattern plays |
| A modulator is linked to a setting of a letter | The letter sets the place. The modulator moves round that place |
| A knob is turned by hand while its letter plays | The hand has it until the next cell |
| The song is played from its start, twice | It sounds the same both times, and as the render |
| Play starts in the middle of the song | Each playing pattern gives its last value above that place. A value from an earlier pattern is not there (limit of the first build) |
| Pattern mode | Automation tracks do nothing there, so no column is grey because of them. The order of owners works as in the song |
| The launcher | A slot that starts takes the letter if its owner is higher than the one that has it |

**Recording**

| Case | What happens |
|---|---|
| The switch is off and a knob is turned during a recording | Nothing is kept. The knob stays where it was put |
| The switch is off and the launcher records | The blocks are cleared. The automation tracks stay |
| The switch is on | As today. Each new track then takes its setting from the letters |
| A controller of the controller editor is moved during a recording | Recorded on the lane of its view, as before |

## 7. How it is stored and played

In the project:

```rust
/// Document::letters, by letter.
pub struct Letter {
    pub name: String,
    pub moves: Vec<Assignment>,
    /// The owners, the highest first.
    pub order: Vec<Id>,
}

pub struct Assignment {
    pub target: ParamRef,
    pub how: How,
}

pub enum How {
    Range { min: f32, max: f32, curve: Curve, inverse: bool },
    /// For each stretch: its first value, its last value, and the position.
    Positions { values: Vec<(u8, u8, usize)>, default: usize },
}

/// Pattern::letters: the cells of each letter column, by row.
pub letters: BTreeMap<char, BTreeMap<u32, u8>>,

/// Document::knobs_to_tracks: the switch of 4.9.
pub knobs_to_tracks: bool,
```

`min` and `max` are places along the travel of the knob, from 0 to 1, as a controller has them. `order` is what the user wants: the order that counts is `Document::owners_of(letter)`, which leaves out an owner with no column of the letter and puts a new owner at the end. `Curve` and `ParamRef` are the ones that the controllers use. `ParamColumn` stays for the recorded moves of controllers, and for the old columns of 4.10.

In the engine:

- When a plan is made, each assignment becomes a table of 256 values of its setting. A cell is then one look into a table for each assignment. Nothing is worked out and nothing is allocated on the audio thread.
- The events of a pattern say which letters it has columns for. In each piece of sound, the engine first finds, for each letter, the playing pattern whose owner is highest. Only the cells of that pattern are written.
- The automation tracks are written after the patterns.
- When the song starts or jumps, the settings that letters wrote go back to the values of the project, and the playing patterns give their last values above the new place.
- The engine tells the screen who has each letter and what its value is, as it tells the value of a knob today.

## 8. Order of work

Each step leaves a program that works, with tests.

| Step | What | What it needs |
|---|---|---|
| 1 | **The volume from 00 to FF.** The new save format, the conversion of volumes, MIDI in and out | Nothing |
| 2 | **Letters with the full range.** Letters in the project, the conversion of parameter columns, letter columns in the pattern editor, the menu of a knob, the engine plays them | 1 |
| 3 | **The Letters tab.** Min, max, curve, inverse, the tables of switches, the names, the slider to try | 2 |
| 4 | **Who has it.** The order of owners, the automation tracks after the patterns, the grey states | 2 |
| 5 | **Start and jump.** Back to the knobs, and the last value above | 2 |
| 6 | **The switch "Knobs to automation tracks"** in the song editor | Nothing |

Later, if wanted:

- **The last value from earlier patterns.** At a start in the timeline, each letter gets its last cell before that place from any block of the song. This closes the limit of 4.8 for the timeline. The launcher has no such past.
- **Cells that a variation overwrites**, so that a variation can have a sweep of its own.
- **Record a knob into its letter column in pattern mode.** The cell is the value that puts the setting nearest to the knob. It cannot be exact for a table, and it moves the other settings of the letter too.
- **A switch on an automation track** that puts it out of the song without deleting it, so that the letters have its setting again.
- **More to assign:** the volume and pan of the mixer, the settings of links.

## 9. What was decided

The first form of this design left six choices open. The user answered on 2026-12-27: the volume is not the letter V, and "the defaults on the choices are fine".

| | Choice | Decided |
|---|---|---|
| 1 | Where a letter is edited: the Letters tab (G02) or the panel of the pattern (G03) | The tab |
| 2 | The words "letter" and "letter column" | These words |
| 3 | When the settings go back to their knobs: at each start of play, at stop, or never (as today) | At each start |
| 4 | Whether the volume is the letter V, and whether it can move settings | No. The volume is a column of each track, and V is a free letter |
| 5 | Whether "Knobs to automation tracks" is off at first | Off |
| 6 | Whether the last value from earlier patterns is in the first build | Later |

Nothing is open.

## 10. As built

Steps 1 to 6 of section 8 are built, in save format 47. The list after "Later, if wanted" is not built. What the build decided where this text left room, or does in another way:

**In the project**

- A letter with no setting, no name and no order is not kept in the project. A pattern can still have its column.
- The table of a switch in an old project is made when the project is opened, not when the save format is changed: only the program knows the positions of a setting.
- The steps of the history of an old project are not changed to letters. Their cell volumes are changed to the new scale. A step that does not fit the project any more ends the history there.
- `AddParamColumn` is gone. `RemoveParamColumn` stays for the old columns of 4.10.

**On the screen**

- On the Letters tab, MIN and MAX are two dials on one line, with the value beside each. The curve and "Inverse" are on a second line.
- "Clear the letter" stands beside "+ Setting", in the head of the list of settings. The slider to try the letter has the whole width of the card.
- The order of owners is changed with "up" and "down", not by a drag.
- The Letters tab has no keys of its own. The command "Letters" has no key.
- The list of letters says "2 settings - no column" for a letter that moves something and has no column.
- The card "AT THE CURSOR" in the panel of a pattern shows each setting on two lines: its name, then what 00 and FF give it.
- The panel of a pattern scrolls where the window is too low for it.
- A letter column is not drawn inside a block of the song or a slot of the launcher.

**In the pattern editor**

- Stretch, squash, "put a row in" and "take a row out" work in a letter column as in a track.
- A paste of notes does not go into a letter column, and a paste of values does not go into a track.

**While it plays**

- With "Knobs to automation tracks" off, a knob that is turned during a recording is turned. Only the recording of it is left out.
- A frozen module: the list of what a frozen sound is made of holds the letters that move a setting of the module (their settings and their order, not their names) and the patterns with their columns. A change that would alter the frozen sound is refused, as it is for every other thing in that list.
- A value that is given by hand (the slider "TRY") to a module that has not made sound yet is lost: the first piece of sound of a module takes the values of the project.
- A module with no link to the output reports no moved value, so its knob does not say what a letter gave it.

**Limits**

- A start in the middle of the song looks only at the patterns that play there (4.8).
- The cells of a letter column are the same in a pattern and in all its variations.
- Record in pattern mode does not write a knob into its letter column.
