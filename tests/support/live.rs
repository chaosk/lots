//! A storyteller's browser at an open board, and the example files.

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use lots_types::rooms::command::{Command, Warning};
use lots_types::rooms::game::Seat;
use lots_types::rooms::view::{Board, View};
use lots_types::rooms::{Asked, Files, Imported, Told};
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
    /// The newest view.
    pub board: Board,
    pub number: u64,
    pub content: String,
}

impl Browser {
    /// Imports the example files.
    pub async fn import(&self) -> Files {
        let response = self.post("/api/packs", &json!({ "text": PACK })).await;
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
        self.post("/api/rooms", &json!({ "code": code })).await
    }

    /// Creates a room with the example files, and gives its code.
    pub async fn start_room(&self) -> String {
        let files = self.import().await;
        let code = format!("room-{}", Uuid::now_v7().simple());
        let response = self.create(&code).await;
        assert_eq!(response.status(), 200, "{}", response.text().await.unwrap());
        let path = format!("/api/rooms/{code}/content");
        assert_eq!(self.put(&path, &files).await.status(), 204);
        code
    }

    fn live_request(&self, room: &str) -> tungstenite::handshake::client::Request {
        let address = format!("{}/api/rooms/{room}/live", self.url.replace("http:", "ws:"));
        let mut request = address.into_client_request().unwrap();
        let headers = request.headers_mut();
        if let Some(origin) = &self.origin {
            headers.insert("origin", origin.parse().unwrap());
        }
        let cookie = self.session.clone().or_else(|| {
            let cookies = self.cookies.cookies(&self.url.parse().unwrap())?;
            Some(cookies.to_str().unwrap().to_string())
        });
        if let Some(cookie) = cookie {
            headers.insert("cookie", cookie.parse().unwrap());
        }
        request
    }

    /// Opens a room's board and waits for the first view.
    pub async fn open(&self, room: &str) -> Live {
        let (socket, _) = connect_async(self.live_request(room)).await.unwrap();
        let mut live = Live {
            socket,
            board: empty(),
            number: 0,
            content: String::new(),
        };
        live.view().await;
        live
    }

    /// The status with which the server refuses to open a board.
    pub async fn cannot_open(&self, room: &str) -> u16 {
        match connect_async(self.live_request(room)).await {
            Err(tungstenite::Error::Http(response)) => response.status().as_u16(),
            other => panic!("expected a refusal, got {other:?}"),
        }
    }
}

fn empty() -> Board {
    let content = lots_types::rooms::content::Pack::read(PACK).unwrap();
    let content = lots_types::rooms::content::Content::read(&content, SCRIPT).unwrap();
    let who = Uuid::nil();
    let View::Storyteller(board) = lots_types::rooms::game::Game::new(who)
        .view(&content, who)
        .unwrap();
    *board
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
                    if let Told::View {
                        number,
                        content,
                        view: View::Storyteller(board),
                        ..
                    } = &told
                    {
                        assert_eq!(*number, self.number + 1, "views are numbered one by one");
                        (self.number, self.board) = (*number, *board.clone());
                        self.content.clone_from(content);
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

    /// Whether nothing at all arrives for a while.
    pub async fn hears_nothing(&mut self) -> bool {
        let quiet = Duration::from_millis(300);
        tokio::time::timeout(quiet, self.next()).await.is_err()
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
                Ok(Told::View { .. }) => {}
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
