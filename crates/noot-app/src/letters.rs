//! Letters: a letter of the project, A to Z, moves settings of modules from the cells of its
//! column in a pattern.

use crate::{Action, App, Tab, show_value};
use noot_doc::{Assignment, How, Id, LETTERS, ParamRef, Pattern};
use noot_module_api::from_knob;

/// Why the cells of a letter column do nothing now.
#[derive(Clone, Debug, PartialEq)]
pub enum Grey {
    /// The play mode is Song, and every setting of the letter has an automation track.
    Song,
    /// A pattern of this owner, which is higher in the order of the letter, has the letter.
    Owner(Id),
    /// The letter moves no setting.
    Nothing,
}

/// A letter column of the pattern in the editor, as its heading shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct LetterColumn {
    pub grey: Option<Grey>,
    /// The play mode is Song, and some settings of the letter have an automation track and
    /// some have none.
    pub half: bool,
}

/// The number of a letter, from 0 for A.
fn number(letter: char) -> usize {
    (letter as usize).wrapping_sub('A' as usize)
}

/// Reads the cell values of a position of a table as they are typed: "00, 02, 40-7F".
pub fn parse_values(text: &str) -> Result<Vec<(u8, u8)>, String> {
    let value = |digits: &str| {
        let digits = digits.trim();
        let read = u8::from_str_radix(digits, 16).ok().filter(|_| digits.len() <= 2);
        read.ok_or(format!("\"{digits}\" is not a value from 00 to FF"))
    };
    let stretch = |part: &str| match part.split_once('-') {
        Some((first, last)) => {
            let (first, last) = (value(first)?, value(last)?);
            Ok((first.min(last), first.max(last)))
        }
        None => value(part).map(|one| (one, one)),
    };
    text.split([',', ' ']).filter(|part| !part.trim().is_empty()).map(stretch).collect()
}

/// The cell values of a position of a table as they are typed: "00, 02, 40-7F".
pub fn show_values(stretches: &[(u8, u8)]) -> String {
    let show = |(first, last): &(u8, u8)| match first == last {
        true => format!("{first:02X}"),
        false => format!("{first:02X}-{last:02X}"),
    };
    stretches.iter().map(show).collect::<Vec<_>>().join(", ")
}

impl App {
    /// How a letter moves a setting at first: across the whole travel of its knob, or for a
    /// setting with positions by a table.
    pub fn how_at_first(&self, target: ParamRef) -> Option<How> {
        let positions = self.setting(target.module, target.param)?.labels.as_slice().len();
        Some(if positions == 0 { How::FULL } else { How::positions(positions) })
    }

    /// What stands under a letter in the heading of its column: its name, or with no name
    /// its first setting, and how many more it moves: "cutoff +2".
    pub fn letter_head(&self, letter: char) -> String {
        let Some(of) = self.doc().letters.get(&letter) else { return String::new() };
        let first = of.moves.first().and_then(|first| self.setting(first.target.module, first.target.param));
        match (of.name.is_empty(), first) {
            (false, _) => of.name.clone(),
            (true, Some(first)) if of.moves.len() > 1 => format!("{} +{}", first.name.as_str(), of.moves.len() - 1),
            (true, Some(first)) => first.name.as_str().into(),
            (true, None) => String::new(),
        }
    }

    /// The value that a cell gives the setting of an assignment, as it is read: "900 Hz".
    /// None for a setting that is not there, or whose time is held in beats.
    pub fn assignment_value(&self, assignment: &Assignment, cell: u8) -> Option<String> {
        let ParamRef { module, param } = assignment.target;
        let about = self.setting(module, param).filter(|_| !self.assignment_rests(assignment))?;
        Some(show_value(about, noot_engine::letter_value(about, &assignment.how, cell)))
    }

    /// True for an assignment that does nothing now: its module is not there, or its
    /// setting is a time that is held in beats.
    pub fn assignment_rests(&self, assignment: &Assignment) -> bool {
        let ParamRef { module, param } = assignment.target;
        let held = self.doc().module(module).is_some_and(|module| module.beats.contains_key(&param));
        held || self.setting(module, param).is_none()
    }

    /// What a value of a letter does: "Bass cutoff 900 Hz, Bass resonance 43 %".
    pub fn letter_does(&self, letter: char, value: u8) -> String {
        let moves = self.doc().letters.get(&letter).into_iter().flat_map(|letter| &letter.moves);
        let does = |assignment: &Assignment| {
            let ParamRef { module, param } = assignment.target;
            Some(format!("{} {}", self.setting_name(module, param), self.assignment_value(assignment, value)?))
        };
        moves.filter_map(does).collect::<Vec<_>>().join(", ")
    }

    /// The letters that move a setting, for the mark beside its knob.
    pub fn letters_of(&self, module: Id, param: usize) -> Vec<char> {
        self.doc().letters_of(ParamRef { module, param }).collect()
    }

    /// The owner of the pattern that has a letter now, while one plays.
    pub fn letter_owner(&self, letter: char) -> Option<Id> {
        self.engine.letter_owner(number(letter))
    }

    /// The value of the cell of a letter that was played last, since play started.
    pub fn letter_now(&self, letter: char) -> Option<u8> {
        self.engine.letter_value(number(letter))
    }

    /// The settings of a letter that have an automation track, where those tracks count:
    /// in the play mode Song.
    pub fn letter_tracks(&self, letter: char) -> Vec<ParamRef> {
        let moves = self.doc().letters.get(&letter).into_iter().flat_map(|letter| &letter.moves);
        let has_track = |target: &ParamRef| self.doc().automation_of(target.module, target.param).is_some();
        moves.map(|assignment| assignment.target).filter(|target| self.view.song_mode && has_track(target)).collect()
    }

    /// How the column of a letter in a pattern is drawn.
    pub fn letter_column(&self, pattern: &Pattern, letter: char) -> LetterColumn {
        let moves = self.doc().letters.get(&letter).map_or(0, |letter| letter.moves.len());
        let tracks = self.letter_tracks(letter).len();
        // A pattern of a higher owner has the letter while both play.
        let order = self.doc().owners_of(letter);
        let place = |owner: Id| order.iter().position(|id| *id == owner);
        let above = |owner: &Id| place(*owner) < place(pattern.module);
        let higher = self.letter_owner(letter).filter(|owner| *owner != pattern.module).filter(above);
        let grey = match (moves, higher) {
            (0, _) => Some(Grey::Nothing),
            _ if tracks == moves => Some(Grey::Song),
            (_, Some(owner)) => Some(Grey::Owner(owner)),
            _ => None,
        };
        LetterColumn { grey, half: tracks > 0 && tracks < moves }
    }

    /// What pointing at a knob says of the letters that move it: "In the letters A and C".
    pub fn in_letters(&self, module: Id, param: usize) -> Option<String> {
        let letters: Vec<String> = self.letters_of(module, param).iter().map(char::to_string).collect();
        match letters.len() {
            0 => None,
            1 => Some(format!("In the letter {}", letters[0])),
            _ => Some(format!("In the letters {}", letters.join(", "))),
        }
    }

    /// Does the action if it is one for a letter. Hands it back if it is not.
    pub(crate) fn letter_action(&mut self, action: Action) -> Result<(), Action> {
        use Action::*;
        match action {
            ShowLetter(letter) => {
                if LETTERS.contains(&letter) {
                    (self.view.letter, self.view.tab) = (letter, Tab::Letters);
                }
            }
            LetterColumn(letter) => self.toggle_letter_column(letter),
            AssignLetter { letter, target, alone } => self.assign_letter(letter, target, alone),
            SetAssignment { letter, target, how, done } => {
                let name = self.setting_name(target.module, target.param);
                self.drag(format!("Change how {letter} moves {name}"), done, |e| e.assign_letter(letter, target, how));
            }
            SetPositionValues { letter, target, position, text } => {
                let Some(mut how) = self.assignment(letter, target).map(|assignment| assignment.how.clone()) else {
                    return Ok(());
                };
                let stretches = match parse_values(&text) {
                    Ok(stretches) => stretches,
                    Err(why) => {
                        self.status = why;
                        return Ok(());
                    }
                };
                let taken = how.set_values(position, &stretches);
                let name = self.setting_name(target.module, target.param);
                if self
                    .edit(&format!("Change the values of {name} in {letter}"), |e| e.assign_letter(letter, target, how))
                    && taken > 0
                {
                    let values = if taken == 1 { "1 value".into() } else { format!("{taken} values") };
                    self.status = format!("{values} left the position that had them: a value chooses one position");
                }
            }
            UnassignLetter { letter, target } => {
                let name = self.setting_name(target.module, target.param);
                self.edit(&format!("Take {name} out of the letter {letter}"), |e| e.unassign_letter(letter, target));
            }
            NameLetter { letter, name } => {
                let name = name.trim().to_string();
                self.edit(&format!("Name the letter {letter}"), |e| e.change_letter(letter, |of| of.name = name));
            }
            ClearLetter(letter) => {
                let columns =
                    self.doc().patterns.iter().filter(|p| p.base.is_none() && p.letters.contains_key(&letter));
                let columns = columns.count();
                if self.edit(&format!("Clear the letter {letter}"), |e| e.clear_letter(letter)) {
                    self.status = match columns {
                        0 => format!("The letter {letter} is cleared"),
                        1 => {
                            format!("The letter {letter} is cleared. Its column stays in 1 pattern, and moves nothing")
                        }
                        _ => format!(
                            "The letter {letter} is cleared. Its columns stay in {columns} patterns, and move nothing"
                        ),
                    };
                }
            }
            OrderLetter { letter, owner, to } => {
                let mut order = self.doc().owners_of(letter);
                let Some(from) = order.iter().position(|id| *id == owner) else { return Ok(()) };
                let owner = order.remove(from);
                order.insert(to.min(order.len()), owner);
                self.edit(&format!("Change who has the letter {letter} first"), |e| e.set_letter_order(letter, order));
            }
            TryLetter { letter, value } => {
                if LETTERS.contains(&letter) {
                    self.engine.set_letter(number(letter), value);
                    let does = self.letter_does(letter, value);
                    self.status = match does.is_empty() {
                        true => format!("{letter} moves nothing yet"),
                        false => format!("{letter} at {value:02X}: {does}"),
                    };
                }
            }
            SetKnobsToTracks(on) => {
                let label = if on { "Keep knobs as automation tracks" } else { "Keep no knobs as automation tracks" };
                if self.edit(label, |e| e.set_knobs_to_tracks(on)) {
                    self.status = match on {
                        true => "A knob that is turned while the song editor records becomes an automation track. \
                                 The track then has its setting for the whole song, and no letter moves it there"
                            .into(),
                        false => "A knob that is turned while the song editor records is not kept".into(),
                    };
                }
            }
            other => return Err(other),
        }
        Ok(())
    }

    fn assignment(&self, letter: char, target: ParamRef) -> Option<&Assignment> {
        self.doc().letters.get(&letter)?.moves.iter().find(|assignment| assignment.target == target)
    }

    /// Gives the pattern in the editor a column of a letter, with the cursor in it, or takes
    /// the column away with its cells.
    fn toggle_letter_column(&mut self, letter: char) {
        let Some(pattern) = self.pattern().cloned() else { return };
        if self.draws_lines() {
            self.status = "The pattern of a modulator has lines to draw, and no letter columns".into();
            return;
        }
        if pattern.letters.contains_key(&letter) {
            let cells = pattern.letters[&letter].len();
            if self.edit(&format!("Take the column of {letter} away"), |e| e.remove_letter_column(pattern.id, letter)) {
                self.view.anchor = None;
                self.status = match cells {
                    0 => format!("The column of {letter} is taken away"),
                    1 => format!("The column of {letter} is taken away with its 1 cell. Undo brings it back"),
                    _ => format!("The column of {letter} is taken away with its {cells} cells. Undo brings them back"),
                };
            }
            return;
        }
        if !self.edit(&format!("Add a column of {letter}"), |e| e.add_letter_column(pattern.id, letter)) {
            return;
        }
        let place = self.pattern().and_then(|p| p.letters.keys().position(|of| *of == letter)).unwrap_or(0);
        self.view.cursor = crate::Cursor { track: pattern.tracks.len() + place, part: 1, ..self.view.cursor };
        self.view.anchor = None;
        let does = self.letter_head(letter);
        self.status = match does.is_empty() {
            true => format!("{letter} moves nothing yet: give it a setting from the menu of a knob"),
            false => format!("A column of {letter} ({does}): type values from 00 to FF"),
        };
    }

    /// From the menu of a knob: gives the setting to a letter, or takes it out of a letter
    /// that has it. With `alone` the letter is cleared first, so that it moves only this
    /// setting.
    fn assign_letter(&mut self, letter: char, target: ParamRef, alone: bool) {
        let Some(how) = self.how_at_first(target) else { return };
        let name = self.setting_name(target.module, target.param);
        if self.doc().module(target.module).is_some_and(|module| module.beats.contains_key(&target.param)) {
            self.status = format!("{name} is held in beats, and no letter moves it");
            return;
        }
        let had = self.doc().letters.get(&letter).map_or(0, |of| of.moves.len());
        let has = self.assignment(letter, target).is_some();
        if has && !alone {
            if self.edit(&format!("Take {name} out of the letter {letter}"), |e| e.unassign_letter(letter, target)) {
                self.status = format!("{name} is out of the letter {letter}");
            }
            return;
        }
        let gone = if alone { had - has as usize } else { 0 };
        let label = match alone {
            true => format!("Give the letter {letter} only {name}"),
            false => format!("Give {name} to the letter {letter}"),
        };
        let done = self.edit(&label, |e| {
            if alone {
                e.clear_letter(letter)?;
            }
            e.assign_letter(letter, target, how)
        });
        if !done {
            return;
        }
        let columns = self.doc().patterns.iter().filter(|p| p.base.is_none() && p.letters.contains_key(&letter));
        let columns = match columns.count() {
            0 => "No pattern has a column of it yet".to_string(),
            1 => "1 pattern has a column of it".into(),
            many => format!("{many} patterns have a column of it"),
        };
        self.status = match (alone, gone) {
            (true, 0) => format!("{name} is the only setting of the letter {letter}. {columns}"),
            (true, 1) => format!("The letter {letter} was cleared: 1 setting went. It moves only {name}. {columns}"),
            (true, _) => {
                format!("The letter {letter} was cleared: {gone} settings went. It moves only {name}. {columns}")
            }
            (false, _) => format!("{name} is in the letter {letter}. {columns}"),
        };
    }

    /// When a project is opened: a setting with positions that a letter moves across the
    /// travel of its knob gets a table that gives each position the values that chose it.
    /// A project from before the letters has such settings. The values of a position that
    /// the setting no longer has go to the default.
    pub(crate) fn settle_letters(&self, doc: &mut noot_doc::Document) {
        let about = |target: ParamRef| {
            let module = doc.modules.iter().find(|module| module.id == target.module)?;
            self.descriptor(&module.kind)?.params.as_slice().get(target.param)
        };
        let mut tables = Vec::new();
        for (letter, of) in &doc.letters {
            for (at, assignment) in of.moves.iter().enumerate() {
                let Some(about) = about(assignment.target).filter(|about| !about.labels.as_slice().is_empty()) else {
                    continue;
                };
                let positions = about.labels.as_slice().len();
                if let How::Positions { values, default } = &assignment.how
                    && (*default >= positions || values.iter().any(|value| value.2 >= positions))
                {
                    let values = values.iter().filter(|value| value.2 < positions).copied().collect();
                    let default = if *default < positions { *default } else { 0 };
                    tables.push((*letter, at, How::Positions { values, default }));
                }
                if let How::Range { .. } = assignment.how {
                    let mut how = How::Positions { values: Vec::new(), default: 0 };
                    for position in 0..positions {
                        let chooses = |cell: &u8| {
                            let noot_doc::Moved::Knob(knob) = assignment.how.at(*cell) else { return false };
                            from_knob(about, knob).round() as usize == position
                        };
                        let cells: Vec<(u8, u8)> = (0..=u8::MAX).filter(chooses).map(|cell| (cell, cell)).collect();
                        how.set_values(position, &cells);
                    }
                    tables.push((*letter, at, how));
                }
            }
        }
        for (letter, at, how) in tables {
            doc.letters.get_mut(&letter).expect("it was there a moment ago").moves[at].how = how;
        }
    }
}
