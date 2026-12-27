//! A browser in a session, and the example files.

use std::collections::VecDeque;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use lots_types::sessions::command::{Command, Warning};
use lots_types::sessions::game::Seat;
use lots_types::sessions::session::{Around, Session};
use lots_types::sessions::view::{Board, PlayerView, Public, SpectatorView, View};
use lots_types::sessions::{Asked, Entered, Files, Imported, Told};
use reqwest::cookie::CookieStore;
use serde_json::json;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::{self, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};
use uuid::Uuid;

use super::Browser;

pub const PACK: &str = include_str!("../../content/example/lighthouse.pack.json");
pub const SCRIPT: &str = include_str!("../../content/example/gull-rock.script.json");

pub struct Live {
    socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
    /// The newest view, for a storyteller. Empty for others.
    pub board: Board,
    /// The newest view, whoever this is.
    pub view: Option<View>,
    /// Everything received, as it was sent.
    pub heard: Vec<String>,
    /// What was said in the chat, and not yet looked at.
    said: VecDeque<(bool, Vec<String>)>,
    /// Where the page was told to connect, and not yet looked at.
    pub voices: VecDeque<Told>,
    pub code: String,
    pub number: u64,
    pub content: String,
    /// The newest view as it was sent, which changes are to.
    value: serde_json::Value,
}

impl Browser {
    /// Imports the example files.
    pub async fn import(&self) -> Files {
        self.import_with(PACK).await
    }

    /// Imports this pack, with the example script.
    pub async fn import_with(&self, pack: &str) -> Files {
        let response = self.post("/api/packs", &json!({ "text": pack })).await;
        assert_eq!(response.status(), 200, "{}", response.text().await.unwrap());
        let pack: Imported = response.json().await.unwrap();
        let body = json!({ "text": SCRIPT, "pack": pack.entry.id });
        let response = self.post("/api/scripts", &body).await;
        assert_eq!(response.status(), 200, "{}", response.text().await.unwrap());
        let script: Imported = response.json().await.unwrap();
        Files {
            pack: pack.entry.id,
            script: script.entry.id,
        }
    }

    /// The example files that LOTS offers itself.
    pub async fn example(&self) -> Files {
        let response = self.post("/api/example", &json!({})).await;
        assert_eq!(response.status(), 200, "{}", response.text().await.unwrap());
        response.json().await.unwrap()
    }

    pub async fn create(&self, code: &str) -> reqwest::Response {
        self.post("/api/sessions", &json!({ "code": code })).await
    }

    /// Creates a session with the example files, and gives its code.
    pub async fn start_session(&self) -> String {
        self.start_session_with(PACK).await
    }

    /// Creates a session with this pack and the example script.
    pub async fn start_session_with(&self, pack: &str) -> String {
        let files = self.import_with(pack).await;
        let code = format!("session-{}", Uuid::now_v7().simple());
        let response = self.create(&code).await;
        assert_eq!(response.status(), 200, "{}", response.text().await.unwrap());
        let path = format!("{}/content", self.session(&code).await);
        assert_eq!(self.put(&path, &files).await.status(), 204);
        code
    }

    pub async fn enter(&self, code: &str) -> reqwest::Response {
        let path = format!("/api/sessions/{code}/enter");
        self.post(&path, &json!({})).await
    }

    /// Enters a session, and gives the address of everything about it.
    pub async fn session(&self, code: &str) -> String {
        let response = self.enter(code).await;
        assert_eq!(response.status(), 200, "{}", response.text().await.unwrap());
        let entered: Entered = response.json().await.unwrap();
        format!("/api/sessions/{}", entered.id)
    }

    fn live_request(&self, session: &str) -> tungstenite::handshake::client::Request {
        let address = format!("{}{session}/live", self.url.replace("http:", "ws:"));
        let mut request = address.into_client_request().unwrap();
        let headers = request.headers_mut();
        if let Some(origin) = &self.origin {
            headers.insert("origin", origin.parse().unwrap());
        }
        let cookie = self.device.clone().or_else(|| {
            let cookies = self.cookies.cookies(&self.url.parse().unwrap())?;
            Some(cookies.to_str().unwrap().to_string())
        });
        if let Some(cookie) = cookie {
            headers.insert("cookie", cookie.parse().unwrap());
        }
        request
    }

    /// Enters a session by its code and waits for the first view.
    pub async fn open(&self, code: &str) -> Live {
        let session = self.session(code).await;
        let socket = match connect_async(self.live_request(&session)).await {
            Ok((socket, _)) => socket,
            // Let go of in between, as someone away too long is: a browser
            // enters again, and so does this.
            Err(tungstenite::Error::Http(refused)) if refused.status() == 404 => {
                let session = self.session(code).await;
                connect_async(self.live_request(&session)).await.unwrap().0
            }
            Err(error) => panic!("{error}"),
        };
        let mut live = Live {
            socket,
            board: empty(),
            view: None,
            heard: Vec::new(),
            code: String::new(),
            said: VecDeque::new(),
            voices: VecDeque::new(),
            number: 0,
            value: serde_json::Value::Null,
            content: String::new(),
        };
        live.view().await;
        live
    }

    /// The status with which the server refuses to connect to a session, by its
    /// address.
    pub async fn cannot_open(&self, session: &str) -> u16 {
        match connect_async(self.live_request(session)).await {
            Err(tungstenite::Error::Http(response)) => response.status().as_u16(),
            other => panic!("expected a refusal, got {other:?}"),
        }
    }
}

fn empty() -> Board {
    let content = lots_types::sessions::content::Pack::read(PACK).unwrap();
    let content = lots_types::sessions::content::Content::read(&content, SCRIPT).unwrap();
    let who = Uuid::nil();
    match Session::new(who, 0).view(&content, who, &Around::default()) {
        Some(View::Storyteller(board)) => *board,
        _ => unreachable!(),
    }
}

impl Live {
    /// The next thing the server says, or the code it closed with.
    pub async fn next(&mut self) -> Result<Told, u16> {
        loop {
            let message = tokio::time::timeout(Duration::from_secs(8), self.socket.next())
                .await
                .expect("the server to say something");
            match message {
                Some(Ok(Message::Text(text))) => {
                    let told: Told = serde_json::from_str(&text).unwrap();
                    self.heard.push(text.to_string());
                    let view = match &told {
                        Told::View {
                            number,
                            content,
                            code,
                            view,
                            ..
                        } => {
                            assert_eq!(*number, self.number + 1, "views are numbered one by one");
                            self.content.clone_from(content);
                            self.code.clone_from(code);
                            self.value = serde_json::to_value(view).unwrap();
                            Some((*number, view.clone()))
                        }
                        Told::Changes {
                            number, changes, ..
                        } => {
                            assert_eq!(*number, self.number + 1, "changes are numbered too");
                            assert!(!changes.is_empty(), "a change with nothing in it");
                            let fits = lots_types::changes::apply(&mut self.value, changes);
                            assert!(fits, "changes to another view");
                            let view = serde_json::from_value(self.value.clone()).unwrap();
                            Some((*number, view))
                        }
                        _ => None,
                    };
                    if let Some((number, view)) = view {
                        self.number = number;
                        self.board = match &view {
                            View::Storyteller(board) => *board.clone(),
                            _ => empty(),
                        };
                        self.view = Some(view);
                    }
                    if matches!(told, Told::Voice { .. }) {
                        self.voices.push_back(told.clone());
                    }
                    if let Told::Chat { afresh, messages } = &told {
                        let texts = messages.iter().map(|one| one.text.clone());
                        self.said.push_back((*afresh, texts.collect()));
                    }
                    return Ok(told);
                }
                Some(Ok(Message::Close(frame))) => return Err(frame.map_or(0, |f| f.code.into())),
                Some(Ok(_)) => {}
                Some(Err(_)) | None => return Err(0),
            }
        }
    }

    async fn view(&mut self) {
        assert!(matches!(self.next().await, Ok(Told::View { .. })));
    }

    /// Lets go of what was heard, for a test that hears a great deal.
    pub fn forget(&mut self) {
        self.heard.clear();
        self.said.clear();
        self.voices.clear();
    }

    /// The seat this player is in.
    pub fn seat_of_mine(&self) -> Uuid {
        self.player().own.seat
    }

    /// What is said next in the chat, and whether that is all of it.
    pub async fn hears(&mut self) -> (bool, Vec<String>) {
        loop {
            if let Some(said) = self.said.pop_front() {
                return said;
            }
            self.next().await.unwrap();
        }
    }

    /// Waits until the newest view is as hoped.
    #[track_caller]
    pub fn sees(&mut self, hoped: impl Fn(&View) -> bool) -> impl Future<Output = ()> {
        let caller = std::panic::Location::caller();
        async move {
            while !self.view.as_ref().is_some_and(&hoped) {
                let told = self.next().await;
                assert!(told.is_ok(), "closed with {told:?} at {caller}");
            }
        }
    }

    #[track_caller]
    pub fn player(&self) -> &PlayerView {
        match &self.view {
            Some(View::Player(view)) => view,
            other => panic!("not a player: {other:?}"),
        }
    }

    #[track_caller]
    pub fn spectator(&self) -> &SpectatorView {
        match &self.view {
            Some(View::Spectator(view)) => view,
            other => panic!("not a spectator: {other:?}"),
        }
    }

    #[track_caller]
    pub fn public(&self) -> &Public {
        match &self.view {
            Some(View::Player(view)) => &view.public,
            Some(View::Spectator(view)) => &view.public,
            other => panic!("not someone with the public view: {other:?}"),
        }
    }

    /// Sits down in the seat with this name.
    pub async fn sit(&mut self, name: &str) -> Uuid {
        let seats = &self.public().seats;
        let seat = seats.iter().find(|seat| seat.name == name).unwrap().id;
        self.tell(Command::Sit { seat }).await;
        seat
    }

    pub async fn rejected(&mut self, command: Command) -> String {
        match self.ask(&asking(command)).await {
            Told::Rejected { reason, .. } => reason,
            other => panic!("not rejected: {other:?}"),
        }
    }

    /// Whether nothing at all arrives for a while.
    pub async fn hears_nothing(&mut self) -> bool {
        let quiet = Duration::from_millis(300);
        tokio::time::timeout(quiet, self.next()).await.is_err()
    }

    /// Waits for a view with other files, on the same connection.
    pub async fn sees_other_files(&mut self) {
        let before = self.content.clone();
        while self.content == before {
            if let Err(code) = self.next().await {
                panic!("closed with {code}, where the new files should have come");
            }
        }
    }

    pub async fn closes(&mut self) -> u16 {
        loop {
            if let Err(code) = self.next().await {
                return code;
            }
        }
    }

    pub async fn send(&mut self, asked: &Asked) {
        let text = serde_json::to_string(asked).unwrap();
        self.send_text(&text).await;
    }

    pub async fn send_text(&mut self, text: &str) {
        let _ = self.socket.send(Message::text(text)).await;
    }

    /// Sends a command and waits for its answer, following views on the way.
    pub async fn ask(&mut self, asked: &Asked) -> Told {
        self.send(asked).await;
        loop {
            match self.next().await {
                Ok(
                    Told::View { .. }
                    | Told::Changes { .. }
                    | Told::Chat { .. }
                    | Told::Passed { .. }
                    | Told::Voice { .. },
                ) => {}
                Ok(answer) => return answer,
                Err(code) => panic!("closed with {code} instead of answering {asked:?}"),
            }
        }
    }

    pub async fn tell(&mut self, command: Command) {
        let asked = asking(command);
        let answer = self.ask(&asked).await;
        assert_eq!(
            answer,
            Told::Accepted {
                command_id: asked.command_id
            },
            "{asked:?}"
        );
    }

    pub async fn insist(&mut self, command: Command, warnings: Vec<Warning>) {
        let asked = Asked {
            acknowledged: warnings,
            ..asking(command)
        };
        let answer = self.ask(&asked).await;
        assert_eq!(
            answer,
            Told::Accepted {
                command_id: asked.command_id
            }
        );
    }

    pub async fn seat_players(&mut self, count: usize) {
        for number in 1..=count {
            self.tell(Command::AddSeat {
                name: format!("P{number}"),
                to: None,
            })
            .await;
        }
    }

    pub fn seat(&self, name: &str) -> &Seat {
        self.board
            .seats
            .iter()
            .find(|seat| seat.name == name)
            .expect("a seat with that name")
    }

    /// Eight players with characters, in the first day.
    pub async fn play_to_day(&mut self) {
        self.seat_players(8).await;
        self.deal_to_day().await;
    }

    /// Deals characters to the eight seats there are, and goes to the first day.
    pub async fn deal_to_day(&mut self) {
        let characters = [
            "lampkeeper",
            "cook",
            "mapmaker",
            "bellringer",
            "ferrier",
            "netmender",
            "saboteur",
            "fogsinger",
        ];
        self.tell(Command::ChooseCharacters {
            characters: characters.map(str::to_string).to_vec(),
        })
        .await;
        self.tell(Command::Deal).await;
        self.tell(Command::Advance).await;
        self.tell(Command::Advance).await;
    }

    /// Closes the connection as a browser does when its page goes away.
    pub async fn leave(mut self) {
        let _ = self.socket.close(None).await;
    }
}

pub fn asking(command: Command) -> Asked {
    Asked {
        command_id: Uuid::now_v7(),
        command,
        acknowledged: Vec::new(),
    }
}
