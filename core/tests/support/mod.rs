//! A table to play at, with an invented game.
#![allow(dead_code, reason = "each test file uses a part of this")]

use lots_core::command::{Command, Refusal, Rejection, Says, Warning};
use lots_core::content::{Content, Pack, Side};
use lots_core::game::{Given, Nomination, Seat};
use lots_core::session::{Around, Session};
use lots_core::view::{Board, PlayerView, Public, SpectatorView, View};
use serde_json::{Value, json};
use uuid::Uuid;

pub const TELLER: Uuid = Uuid::from_u128(1);

/// Pickers are good and crows evil. Sizes: up to 6 players without bluffs, and
/// 7 to 10 with two.
pub fn content() -> Content {
    content_with(Vec::new(), &[])
}

/// With characters that have the traits of 007, and tokens that take an ability
/// away. Only our own words.
pub fn traits_content() -> Content {
    let extra = vec![
        json!({ "id": "hush", "name": "Hush", "characterType": "picker", "ability": "", "reminders": ["Quiet"],
            "special": [{ "type": "vote", "name": "hidden" }] }),
        json!({ "id": "echo", "name": "Echo", "characterType": "picker", "ability": "", "reminders": ["Loud"],
            "special": [{ "type": "vote", "name": "multiplier", "value": 3 }] }),
        json!({ "id": "twin", "name": "Twin", "characterType": "picker", "ability": "", "reminders": ["Twice"],
            "special": [{ "type": "vote", "name": "multiplier", "value": "2" }] }),
        json!({ "id": "mirror", "name": "Mirror", "characterType": "crow", "ability": "", "reminders": ["Backwards"],
            "special": [{ "type": "vote", "name": "multiplier", "value": -1 }] }),
        json!({ "id": "still", "name": "Still", "characterType": "picker", "ability": "", "reminders": ["Silent"],
            "special": [{ "type": "vote", "name": "multiplier", "value": 0 }] }),
        json!({ "id": "chorus", "name": "Chorus", "characterType": "picker", "ability": "", "reminders": ["Has voice"],
            "special": [{ "type": "vote", "name": "extra-hands", "value": 2 }] }),
        json!({ "id": "elder", "name": "Elder", "characterType": "guest", "ability": "",
            "special": [{ "type": "vote", "name": "dead-only" }] }),
        json!({ "id": "rain", "name": "Rain", "characterType": "season", "ability": "",
            "special": [{ "type": "ability", "name": "ghost-votes", "time": "day" }] }),
        json!({ "id": "flock", "name": "Flock", "characterType": "crow", "ability": "",
            "special": [{ "type": "ability", "name": "pointing", "time": "day", "global": "crow" }] }),
        json!({ "id": "crowd", "name": "Crowd", "characterType": "picker", "ability": "",
            "special": [{ "type": "ability", "name": "pointing" }] }),
        json!({ "id": "gust", "name": "Gust", "characterType": "wind", "ability": "",
            "special": [{ "type": "ability", "name": "pointing" }] }),
        json!({ "id": "veil", "name": "Veil", "characterType": "season", "ability": "",
            "special": [{ "type": "selection", "name": "characters-unknown" }] }),
        json!({ "id": "keeper", "name": "Keeper", "characterType": "picker", "ability": "", "reminders": ["Kept", "Kept"] }),
        json!({ "id": "lantern", "name": "Lantern", "characterType": "picker", "ability": "", "reminders": ["Lit"],
            "special": [{ "type": "reminder", "name": "public" }] }),
        json!({ "id": "mask", "name": "Mask", "characterType": "picker", "ability": "", "remindersGlobal": ["Wears the mask"],
            "special": [{ "type": "reminder", "name": "replace-type", "value": "picker" }] }),
        json!({ "id": "sleeper", "name": "Sleeper", "characterType": "picker", "ability": "", "otherNight": 7,
            "reminders": ["Dreaming"], "special": [{ "type": "reminder", "name": "takes-turn", "value": "Dreaming" }] }),
        json!({ "id": "sprite", "name": "Sprite", "characterType": "picker", "ability": "", "otherNight": 8,
            "reminders": ["Charmed", "Awake"],
            "special": [{ "type": "reminder", "name": "takes-turn", "value": "Charmed", "when": "Awake" }] }),
        json!({ "id": "blight", "name": "Blight", "characterType": "crow", "ability": "", "reminders": ["Weakened"] }),
    ];
    content_with(extra, &["Weakened"])
}

fn content_with(extra: Vec<Value>, no_ability: &[&str]) -> Content {
    let mut characters: Vec<_> = ('a'..='j')
        .map(|letter| {
            json!({ "id": format!("picker-{letter}"), "name": format!("Picker {letter}"),
                    "characterType": "picker", "ability": "", "reminders": ["Ripe"] })
        })
        .collect();
    characters.extend(('a'..='c').map(|letter| {
        json!({ "id": format!("crow-{letter}"), "name": format!("Crow {letter}"),
                "characterType": "crow", "ability": "", "otherNight": 5, "reminders": ["Pecked"] })
    }));
    characters[0]["firstNight"] = json!(3);
    characters[0]["otherNight"] = json!(3);
    characters[1]["firstNight"] = json!(2);
    // It changes the numbers, it is never dealt, and several can have it.
    characters[2]["setup"] = json!(true);
    characters.push(
        json!({ "id": "scarecrow", "name": "Scarecrow", "characterType": "picker", "ability": "",
        "reminders": ["Straw"], "remindersGlobal": ["Is the Scarecrow"],
        "special": [{ "type": "selection", "name": "bag-disabled" }, { "type": "reveal", "name": "replace-character" },
            { "type": "ability", "name": "gives-bluffs" }] }),
    );
    characters.push(
        json!({ "id": "bee", "name": "Bee", "characterType": "picker", "ability": "",
        "special": [{ "type": "selection", "name": "bag-duplicate" }] }),
    );
    characters.push(json!({ "id": "pedlar", "name": "Pedlar", "characterType": "guest", "ability": "", "otherNight": 4 }));
    characters.push(
        json!({ "id": "harvest", "name": "Harvest", "characterType": "season", "ability": "",
        "special": [{ "type": "ability", "name": "distribute-roles" }] }),
    );
    characters.push(json!({ "id": "drought", "name": "Drought", "characterType": "season", "ability": "", "otherNight": 9 }));
    characters.push(
        json!({ "id": "orchardist", "name": "Orchardist", "characterType": "picker", "ability": "",
        "special": [{ "type": "selection", "name": "good-duplicate" }] }),
    );
    characters.push(json!({ "id": "swarm", "name": "Swarm", "characterType": "season", "ability": "",
        "special": [{ "type": "selection", "name": "good-duplicate" }, { "type": "selection", "name": "evil-duplicate" }] }));
    // At any number of players, there are bluffs while it is in play.
    characters.push(
        json!({ "id": "gale", "name": "Gale", "characterType": "wind", "ability": "",
        "special": [{ "type": "ability", "name": "gives-bluffs" }] }),
    );
    characters.extend(extra);
    let on_script: Vec<_> = characters
        .iter()
        .map(|character| character["id"].clone())
        .collect();
    let pack = json!({
        "format": "lots-rules-pack", "formatVersion": 2, "name": "Orchard",
        "characterTypes": [
            { "id": "picker", "name": "Pickers", "color": "#2f6fb3", "kind": "player", "side": "good" },
            { "id": "crow", "name": "Crows", "color": "#b3402f", "kind": "player", "side": "evil" },
            { "id": "guest", "name": "Guests", "color": "#7a5fa8", "kind": "traveller" },
            { "id": "season", "name": "Seasons", "color": "#4f7f6a", "kind": "mutator" },
            { "id": "wind", "name": "Winds", "color": "#4f7f9a", "kind": "mutator" }
        ],
        "setup": { "5": { "picker": 4, "crow": 1 }, "8": { "picker": 6, "crow": 2 } },
        "sizes": [
            { "name": "Small orchard", "min": 5, "max": 6, "bluffs": 0 },
            { "name": "Large orchard", "min": 7, "max": 10, "bluffs": 2 }
        ],
        "deathReminders": ["Pecked"],
        "reminders": [{ "text": "Sweet", "side": "good" }, "Sour"],
        "noAbility": no_ability,
        "locations": ["The mill", "The orchard", "The harbour"],
        "nightSteps": [{ "id": "dusk", "name": "Dusk", "reminder": "Eyes closed.", "firstNight": 1, "otherNight": 1 }],
        "characters": characters
    });
    let pack = Pack::read(&pack.to_string()).unwrap();
    Content::read(&pack, &json!(on_script).to_string()).unwrap()
}

pub struct Table {
    pub session: Session,
    pub around: Around,
    pub content: Content,
    pub now: i64,
    state: u64,
}

impl Table {
    pub fn new() -> Self {
        Self::with_luck(1)
    }

    /// The same table, playing with [`traits_content`].
    pub fn traits(mut self) -> Self {
        self.content = traits_content();
        self
    }

    pub fn with_luck(luck: u64) -> Self {
        let content = content();
        let mut session = Session::new(TELLER, 1_000_000);
        session.use_locations(&content.locations);
        Self {
            session,
            around: Around {
                voice: true,
                ..Around::default()
            },
            content,
            now: 1_000_000,
            state: luck,
        }
    }

    /// Seats called P1, P2 and so on.
    pub fn seated(count: usize) -> Self {
        let mut table = Self::new();
        for number in 1..=count {
            table.tell(Command::AddSeat {
                name: format!("P{number}"),
                to: None,
            });
        }
        table
    }

    /// Seated and dealt: two crows among seven or more, otherwise one.
    pub fn dealt(count: usize) -> Self {
        let mut table = Self::seated(count);
        let crows = if count >= 7 { 2 } else { 1 };
        table.choose(count - crows, crows);
        table.tell(Command::Deal);
        table
    }

    /// In the first day.
    pub fn by_day(count: usize) -> Self {
        let mut table = Self::dealt(count);
        table.tell(Command::Advance);
        table.tell(Command::Advance);
        table
    }

    pub fn choose(&mut self, pickers: usize, crows: usize) {
        let characters = ('a'..='j').take(pickers).map(|l| format!("picker-{l}"));
        let characters = characters.chain(('a'..='c').take(crows).map(|l| format!("crow-{l}")));
        self.tell(Command::ChooseCharacters {
            characters: characters.collect(),
        });
    }

    pub fn ask(
        &mut self,
        who: Uuid,
        command: &Command,
        acknowledged: &[Warning],
    ) -> Result<Session, Refusal> {
        let state = &mut self.state;
        // SplitMix64: enough chance for a test, and the same every time.
        let mut random = || {
            *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut mixed = *state;
            mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            mixed ^ (mixed >> 31)
        };
        let mut given = Given {
            now: self.now,
            random: &mut random,
            around: &self.around,
        };
        self.session
            .handle(&self.content, who, command, acknowledged, &mut given)
    }

    /// Carries out a command that nothing is wrong with.
    #[track_caller]
    pub fn tell(&mut self, command: Command) {
        match self.ask(TELLER, &command, &[]) {
            Ok(session) => self.session = session,
            Err(refusal) => panic!("{command:?} was refused: {refusal:?}"),
        }
    }

    #[track_caller]
    pub fn rejected(&mut self, command: Command) -> Rejection {
        match self.ask(TELLER, &command, &[]) {
            Err(Refusal::Rejected(rejection)) => rejection,
            other => panic!("{command:?} wasn't rejected: {other:?}"),
        }
    }

    /// Checks that a command only warns, then insists on it.
    #[track_caller]
    pub fn insist(&mut self, command: Command) -> Vec<Warning> {
        let warnings = match self.ask(TELLER, &command, &[]) {
            Err(Refusal::Warned(warnings)) => warnings,
            other => panic!("{command:?} didn't warn: {other:?}"),
        };
        self.session = self
            .ask(TELLER, &command, &warnings)
            .expect("an acknowledged command");
        warnings
    }

    pub fn see(&self, who: Uuid) -> Option<View> {
        self.session.view(&self.content, who, &self.around)
    }

    pub fn board(&self) -> Board {
        let Some(View::Storyteller(board)) = self.see(TELLER) else {
            panic!("no board");
        };
        *board
    }

    /// Somebody new, watching.
    pub fn join(&mut self, number: u128, name: &str) -> Uuid {
        let person = Uuid::from_u128(100 + number);
        self.around.names.insert(person, name.into());
        self.session = self
            .session
            .enter(person, self.now)
            .expect("an open session");
        person
    }

    /// Somebody new in an empty seat.
    pub fn join_at(&mut self, number: u128, seat: &str) -> Uuid {
        let person = self.join(number, seat);
        let seat = self.id(seat);
        self.tell_as(person, Command::Sit { seat });
        person
    }

    #[track_caller]
    pub fn tell_as(&mut self, who: Uuid, command: Command) {
        match self.ask(who, &command, &[]) {
            Ok(session) => self.session = session,
            Err(refusal) => panic!("{command:?} was refused: {refusal:?}"),
        }
    }

    #[track_caller]
    pub fn rejected_as(&mut self, who: Uuid, command: Command) -> Rejection {
        match self.ask(who, &command, &[]) {
            Err(Refusal::Rejected(rejection)) => rejection,
            other => panic!("{command:?} wasn't rejected: {other:?}"),
        }
    }

    #[track_caller]
    pub fn player(&self, who: Uuid) -> PlayerView {
        match self.see(who) {
            Some(View::Player(view)) => *view,
            other => panic!("not a player: {other:?}"),
        }
    }

    #[track_caller]
    pub fn spectator(&self, who: Uuid) -> SpectatorView {
        match self.see(who) {
            Some(View::Spectator(view)) => *view,
            other => panic!("not a spectator: {other:?}"),
        }
    }

    #[track_caller]
    pub fn public(&self, who: Uuid) -> Public {
        match self.see(who) {
            Some(View::Player(view)) => view.public,
            Some(View::Spectator(view)) => view.public,
            other => panic!("not someone with the public view: {other:?}"),
        }
    }

    #[track_caller]
    pub fn id(&self, name: &str) -> Uuid {
        self.seat(name).id
    }

    #[track_caller]
    pub fn seat(&self, name: &str) -> Seat {
        let seats = self.board().seats;
        seats
            .into_iter()
            .find(|seat| seat.name == name)
            .expect("a seat with that name")
    }

    pub fn names(&self) -> Vec<String> {
        self.board()
            .seats
            .into_iter()
            .map(|seat| seat.name)
            .collect()
    }

    /// Opens a vote, warnings or not.
    pub fn nominate(&mut self, nominator: &str, nominee: &str) -> Uuid {
        let command = Command::Nominate {
            nominator: self.id(nominator),
            nominee: self.id(nominee),
        };
        match self.ask(TELLER, &command, &[]) {
            Err(Refusal::Warned(_)) => drop(self.insist(command)),
            _ => self.tell(command),
        }
        self.board().votes.last().unwrap().id
    }

    /// Sends the pointer around, if it doesn't go yet, and has the player in this
    /// seat raise a hand, whether someone sits there or not.
    pub fn voted(&mut self, nomination: Uuid, name: &str) {
        let seat = self.id(name);
        let last = |table: &Self| table.session.game.nominations.last().unwrap().clone();
        if last(self).pointer.is_none() {
            self.tell(Command::StartPointer {
                nomination,
                per_seat_ms: 500,
                countdown: false,
            });
        }
        let votes = &mut self.session.game.nominations;
        votes.last_mut().unwrap().voters.push(seat);
    }

    /// Lets the pointer go all the way around.
    pub fn finish(&mut self) {
        while let Some(due) = self.session.due() {
            self.now = due;
            self.session = self.session.catch_up(due).unwrap();
        }
    }

    /// A whole vote, with these many votes from P1 on. Gives how it ended.
    pub fn vote(&mut self, nominator: &str, nominee: &str, votes: usize) -> Nomination {
        let nomination = self.nominate(nominator, nominee);
        for number in 1..=votes {
            self.voted(nomination, &format!("P{number}"));
        }
        self.finish();
        self.tell(Command::CloseVote { nomination });
        self.board().votes.last().unwrap().clone()
    }

    pub fn mark(&mut self, name: &str) {
        let seat = self.id(name);
        self.tell(Command::MarkDeath { seat });
    }

    pub fn add_traveller(&mut self, name: &str) -> Uuid {
        self.tell(Command::AddSeat {
            name: name.into(),
            to: None,
        });
        let seat = self.id(name);
        self.set_character(name, "pedlar");
        self.tell(Command::SetAlignment {
            seat,
            alignment: Some(Side::Evil),
        });
        seat
    }

    /// As if that had been the character they were assigned.
    pub fn deal_to(&mut self, name: &str, character: &str) {
        let id = self.id(name);
        let mut seats = self.session.game.seats.iter_mut();
        let seat = seats.find(|seat| seat.id == id).unwrap();
        seat.character = Some(character.into());
        seat.dealt = seat.character.clone();
    }

    pub fn set_character(&mut self, name: &str, character: &str) {
        let seat = self.id(name);
        self.tell(Command::SetCharacter {
            seat,
            character: Some(character.into()),
        });
    }
}

pub fn custom(text: &str) -> Says {
    Says::Custom { text: text.into() }
}

pub fn label(character: &str, label: &str) -> Says {
    Says::Character {
        character: character.into(),
        label: label.into(),
    }
}
