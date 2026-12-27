//! Many games at once, to see how LOTS holds up (docs/scaling.md). It takes
//! minutes and wants a release build, so it runs only when asked:
//!
//!     cargo test --release --test load -- --ignored --nocapture
//!
//! Settings come from the environment:
//!
//! - `LOTS_LOAD_GAMES`: games at once, 50 by default
//! - `LOTS_LOAD_PLAYERS`: players in each, from 5 to 12, 12 by default
//! - `LOTS_LOAD_SPECTATORS`: who watches each, 5 by default
//! - `LOTS_LOAD_DAYS`: how many days each game lasts, 3 by default
//! - `LOTS_LOAD_PACE_MS`: the longest anyone waits before their next move, 2000 by default
//! - `LOTS_LOAD_CONNECTIONS`: the server's database connections, 10 by default
//! - `LOTS_LOAD_THREADS`: the server's threads, as many as it has processors, 4 by default
//!
//! The browsers are in the same process as the server, so they share its
//! processors. What the server measures itself is reported apart.
//!
//! To measure a server on its own, start one and give its address in
//! `LOTS_LOAD_URL`, its database in `DATABASE_URL`, and its process in
//! `LOTS_LOAD_PID` for how much processor and memory it used. See
//! docs/scaling.md. The two settings of the server above are then its own.

mod support;

use std::collections::HashSet;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use diesel::QueryableByName;
use diesel::sql_types::BigInt;
use diesel_async::RunQueryDsl;
use lots_types::sessions::command::{Command, Says};
use lots_types::sessions::game::Phase;
use lots_types::sessions::messages::Block;
use lots_types::sessions::view::View;
use lots_types::sessions::{Asked, NewMessage, Said, Talk, Told};
use opentelemetry::global;
use opentelemetry_sdk::metrics::data::{AggregatedMetrics, MetricData, ResourceMetrics};
use opentelemetry_sdk::metrics::{
    InMemoryMetricExporterBuilder, PeriodicReader, SdkMeterProvider, Temporality,
};
use std::collections::BTreeMap;
use support::live::{Live, asking};
use support::{Browser, TestApp};
use tokio::sync::{Barrier, Semaphore};
use tokio::task::JoinSet;
use uuid::Uuid;

struct Settings {
    /// A server that runs on its own, instead of one in this process.
    outside: Option<String>,
    /// Its process, to watch.
    pid: Option<String>,
    games: usize,
    players: usize,
    spectators: usize,
    days: u32,
    pace: u64,
    connections: usize,
    threads: usize,
}

fn setting(name: &str, usual: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(usual)
}

impl Settings {
    fn read() -> Self {
        Self {
            outside: std::env::var("LOTS_LOAD_URL").ok(),
            pid: std::env::var("LOTS_LOAD_PID").ok(),
            games: setting("LOTS_LOAD_GAMES", 50),
            players: setting("LOTS_LOAD_PLAYERS", 12).clamp(5, 12),
            spectators: setting("LOTS_LOAD_SPECTATORS", 5),
            days: setting("LOTS_LOAD_DAYS", 3) as u32,
            pace: setting("LOTS_LOAD_PACE_MS", 2000).max(1) as u64,
            connections: setting("LOTS_LOAD_CONNECTIONS", 10),
            threads: setting("LOTS_LOAD_THREADS", 4).max(1),
        }
    }
}

/// What the browsers saw, from every game.
#[derive(Default)]
struct Seen {
    /// From sending a move or a chat message to its answer.
    answers: Vec<Duration>,
    /// The same, for raised hands alone.
    hands: Vec<Duration>,
    /// From the server showing a change to a spectator reading it, in ms.
    lags: Vec<i64>,
    /// Why moves were refused, and how often.
    refused: BTreeMap<String, usize>,
    /// Moves with no answer for 30 seconds.
    unanswered: usize,
    /// Moves whose connection closed before their answer came.
    cut_off: usize,
    /// How connections closed, by code: 0 if the connection broke.
    codes: BTreeMap<u16, usize>,
    /// Connections that the server closed while the game went on.
    closed: usize,
}

type Shared = Arc<Mutex<Seen>>;

fn note(seen: &Shared, change: impl FnOnce(&mut Seen)) {
    change(&mut seen.lock().unwrap_or_else(PoisonError::into_inner));
}

/// Delays that look random and are the same each time.
struct Delays(u64);

impl Delays {
    fn next(&mut self, below: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % below.max(1)
    }

    async fn wait(&mut self, at_most: u64) {
        let wait = self.next(at_most);
        tokio::time::sleep(Duration::from_millis(wait)).await;
    }
}

/// The next thing the server says, or `None` after a quiet while. Nothing heard
/// is kept, so that a long run doesn't fill the memory.
async fn heard(live: &mut Live) -> Option<Result<Told, u16>> {
    let told = tokio::time::timeout(Duration::from_secs(2), live.next())
        .await
        .ok()?;
    live.forget();
    Some(told)
}

fn now_ms() -> i64 {
    jiff::Timestamp::now().as_millisecond()
}

/// Sends what was written, and waits for its answer, following views.
async fn answered(live: &mut Live, text: String, seen: &Shared) -> Option<Told> {
    let sent = Instant::now();
    live.send_text(&text).await;
    let deadline = sent + Duration::from_secs(30);
    while Instant::now() < deadline {
        match heard(live).await {
            None => {}
            Some(Err(code)) => {
                note(seen, |seen| {
                    seen.cut_off += 1;
                    *seen.codes.entry(code).or_default() += 1;
                });
                return None;
            }
            Some(Ok(
                Told::View { .. }
                | Told::Changes { .. }
                | Told::Chat { .. }
                | Told::Passed { .. }
                | Told::Voice { .. },
            )) => {}
            Some(Ok(answer)) => {
                let took = sent.elapsed();
                note(seen, |seen| {
                    seen.answers.push(took);
                    if let Told::Rejected { reason, .. } = &answer {
                        *seen.refused.entry(reason.clone()).or_default() += 1;
                    }
                });
                return Some(answer);
            }
        }
    }
    note(seen, |seen| seen.unanswered += 1);
    None
}

/// Does it, insisting past warnings, as a storyteller who knows the rules.
async fn act(board: &mut Live, command: Command, seen: &Shared) {
    let asked = asking(command);
    let text = serde_json::to_string(&asked).unwrap();
    if let Some(Told::Warning { warnings, .. }) = answered(board, text, seen).await {
        let again = Asked {
            command_id: Uuid::now_v7(),
            acknowledged: warnings,
            ..asked
        };
        answered(board, serde_json::to_string(&again).unwrap(), seen).await;
    }
}

/// Only watches.
async fn watch(mut live: Live, seen: Shared) {
    loop {
        match heard(&mut live).await {
            None => {}
            Some(Err(_)) => return note(&seen, |seen| seen.closed += 1),
            Some(Ok(Told::View { now, .. } | Told::Changes { now, .. })) => {
                let lag = now_ms() - now;
                note(&seen, |seen| seen.lags.push(lag));
            }
            Some(Ok(_)) => {}
        }
    }
}

/// Raises a hand in every vote, a little late, and says something each day.
async fn play(mut live: Live, mut delays: Delays, pace: u64, seen: Shared) {
    let mut raised = HashSet::new();
    let mut spoke = HashSet::new();
    loop {
        match heard(&mut live).await {
            None => {}
            Some(Err(_)) => return note(&seen, |seen| seen.closed += 1),
            Some(Ok(_)) => {}
        }
        let Some(View::Player(view)) = &live.view else {
            continue;
        };
        let counting = view.public.votes.iter().find(|vote| {
            let going = vote
                .pointer
                .as_ref()
                .is_some_and(|pointer| !pointer.is_done());
            going && !raised.contains(&vote.id)
        });
        let day = match view.public.phase {
            Phase::Day { number } => Some(number),
            _ => None,
        };
        if let Some(vote) = counting {
            raised.insert(vote.id);
            delays.wait(pace / 2).await;
            let command = Command::RaiseHand {
                raised: true,
                hands: None,
                sign: Default::default(),
            };
            let text = serde_json::to_string(&asking(command)).unwrap();
            let sent = Instant::now();
            if answered(&mut live, text, &seen).await.is_some() {
                note(&seen, |seen| seen.hands.push(sent.elapsed()));
            }
        } else if let Some(day) = day.filter(|day| !spoke.contains(day)) {
            spoke.insert(day);
            delays.wait(pace).await;
            let said = Said::Chat(NewMessage {
                id: Uuid::now_v7(),
                to: Talk::Everyone,
                text: format!("Day {day}: I trust nobody."),
            });
            answered(&mut live, serde_json::to_string(&said).unwrap(), &seen).await;
        }
    }
}

/// Characters for this many players, as the example pack wants them.
fn characters(players: usize) -> Vec<String> {
    let crew = [
        "lampkeeper",
        "cook",
        "mapmaker",
        "bellringer",
        "ferrier",
        "netmender",
        "signaller",
        "diver",
        "logkeeper",
    ];
    let wreckers = ["saboteur", "fogsinger", "smuggler"];
    let evil = match players {
        5 | 6 => 1,
        7..=9 => 2,
        _ => 3,
    };
    let good = crew.iter().take(players - evil);
    good.chain(wreckers.iter().take(evil))
        .map(|one| one.to_string())
        .collect()
}

struct People {
    players: Vec<Browser>,
    spectators: Vec<Browser>,
}

/// One game: set up, then wait for the others, then played for some days.
/// What every game shares.
#[derive(Clone)]
struct Run {
    settings: Arc<Settings>,
    seen: Shared,
    /// Passed once every game is set up.
    ready: Arc<Barrier>,
    /// Players and spectators, stopped once the games end.
    others: Arc<Mutex<JoinSet<()>>>,
    /// Games set up at once. Thousands of browsers connecting together time out.
    setting_up: Arc<Semaphore>,
}

async fn game(number: usize, storyteller: Browser, people: People, run: Run) {
    let Run {
        settings,
        seen,
        ready,
        others,
        setting_up,
    } = run;
    let pace = settings.pace;
    let turn = setting_up.acquire_owned().await.unwrap();
    let code = storyteller.start_session().await;
    let mut board = storyteller.open(&code).await;
    board.seat_players(settings.players).await;
    let seats: Vec<Uuid> = board.board.seats.iter().map(|seat| seat.id).collect();
    for (at, player) in people.players.iter().take(settings.players).enumerate() {
        let mut live = player.open(&code).await;
        live.sit(&format!("P{}", at + 1)).await;
        let delays = Delays((number * 100 + at + 1) as u64);
        let seen = seen.clone();
        let mut others = others.lock().unwrap();
        others.spawn(play(live, delays, pace, seen));
    }
    for spectator in people.spectators.iter().take(settings.spectators) {
        let live = spectator.open(&code).await;
        others.lock().unwrap().spawn(watch(live, seen.clone()));
    }
    let characters = characters(settings.players);
    board.tell(Command::ChooseCharacters { characters }).await;
    board.tell(Command::Deal).await;
    board.tell(Command::Advance).await;
    drop(turn);
    // Reading while the others are set up, as a browser does. One that stays
    // silent for long is let go of.
    let mut waiting = std::pin::pin!(ready.wait());
    loop {
        tokio::select! {
            _ = &mut waiting => break,
            told = heard(&mut board) => if let Some(Err(_)) = told {
                return note(&seen, |seen| seen.closed += 1);
            },
        }
    }

    let mut delays = Delays(number as u64 + 7);
    let mut dead = HashSet::new();
    for day in 0..settings.days {
        // The night: reminders, messages and a death.
        for _ in 0..3 {
            delays.wait(pace / 2).await;
            let seat = seats[delays.next(seats.len() as u64) as usize];
            let says = Says::Custom {
                text: "Poisoned".into(),
            };
            let reminder = Command::AddReminder {
                seat,
                says,
                cause: false,
                duplicates: true,
            };
            act(&mut board, reminder, &seen).await;
            delays.wait(pace / 2).await;
            let blocks = vec![Block::Text {
                text: format!("Night {}: you learn nothing.", day + 1),
            }];
            act(
                &mut board,
                Command::SendMessage {
                    seats: vec![seat],
                    blocks,
                },
                &seen,
            )
            .await;
        }
        let alive: Vec<Uuid> = seats
            .iter()
            .filter(|seat| !dead.contains(*seat))
            .copied()
            .collect();
        let victim = alive[delays.next(alive.len() as u64) as usize];
        dead.insert(victim);
        act(&mut board, Command::MarkDeath { seat: victim }, &seen).await;
        delays.wait(pace).await;
        act(&mut board, Command::Advance, &seen).await;
        act(&mut board, Command::Announce { seat: victim }, &seen).await;

        // The day: two votes.
        for vote in 0..2 {
            delays.wait(pace).await;
            let at = (day as usize * 2 + vote) % seats.len();
            let (nominator, nominee) = (seats[at], seats[(at + 1) % seats.len()]);
            act(&mut board, Command::Nominate { nominator, nominee }, &seen).await;
            let Some(nomination) = board.board.votes.last().map(|vote| vote.id) else {
                continue;
            };
            let start = Command::StartPointer {
                nomination,
                per_seat_ms: 500,
                countdown: false,
            };
            act(&mut board, start, &seen).await;
            let started = Instant::now();
            while started.elapsed() < Duration::from_secs(30) {
                let vote = board.board.votes.iter().find(|one| one.id == nomination);
                let done = vote.and_then(|one| one.pointer.as_ref());
                if done.is_none_or(|pointer| pointer.is_done()) {
                    break;
                }
                if let Some(Err(_)) = heard(&mut board).await {
                    return note(&seen, |seen| seen.closed += 1);
                }
            }
            act(&mut board, Command::CloseVote { nomination }, &seen).await;
        }
        delays.wait(pace).await;
        act(&mut board, Command::Advance, &seen).await;
    }
}

fn percentile(sorted: &[f64], at: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let index = ((sorted.len() - 1) as f64 * at).round() as usize;
    sorted[index]
}

fn spread(name: &str, mut values: Vec<f64>, unit: &str) {
    values.sort_by(f64::total_cmp);
    let [p50, p95, p99, max] = [0.5, 0.95, 0.99, 1.0].map(|at| percentile(&values, at));
    println!(
        "  {name:<28} n={:<7} p50={p50:.1}{unit} p95={p95:.1}{unit} p99={p99:.1}{unit} max={max:.1}{unit}",
        values.len()
    );
}

/// Count, total, and where the median and 99th percentile fall, as bucket
/// edges, of each histogram the server keeps.
fn server_report(metrics: &ResourceMetrics, seconds: f64) {
    for scope in metrics.scope_metrics() {
        for metric in scope.metrics() {
            let name = metric.name();
            let (count, sum, edges): (u64, f64, Vec<(f64, u64)>) = match metric.data() {
                AggregatedMetrics::F64(MetricData::Histogram(histogram)) => {
                    let mut count = 0;
                    let mut sum = 0.0;
                    let mut buckets: Vec<(f64, u64)> = Vec::new();
                    for point in histogram.data_points() {
                        count += point.count();
                        sum += point.sum();
                        let bounds: Vec<f64> = point.bounds().chain([f64::INFINITY]).collect();
                        for (at, number) in point.bucket_counts().enumerate() {
                            match buckets.get_mut(at) {
                                Some(bucket) => bucket.1 += number,
                                None => buckets.push((bounds[at], number)),
                            }
                        }
                    }
                    (count, sum, buckets)
                }
                AggregatedMetrics::U64(MetricData::Histogram(histogram)) => {
                    let mut count = 0;
                    let mut sum = 0.0;
                    let mut buckets: Vec<(f64, u64)> = Vec::new();
                    for point in histogram.data_points() {
                        count += point.count();
                        sum += point.sum() as f64;
                        let bounds: Vec<f64> = point.bounds().chain([f64::INFINITY]).collect();
                        for (at, number) in point.bucket_counts().enumerate() {
                            match buckets.get_mut(at) {
                                Some(bucket) => bucket.1 += number,
                                None => buckets.push((bounds[at], number)),
                            }
                        }
                    }
                    (count, sum, buckets)
                }
                AggregatedMetrics::U64(MetricData::Sum(total)) => {
                    let value: u64 = total.data_points().map(|point| point.value()).sum();
                    println!("  {name:<28} {value}");
                    continue;
                }
                _ => continue,
            };
            if count == 0 {
                continue;
            }
            let below = |share: f64| {
                let wanted = (count as f64 * share).ceil() as u64;
                let mut so_far = 0;
                for (edge, number) in &edges {
                    so_far += number;
                    if so_far >= wanted {
                        return *edge;
                    }
                }
                f64::INFINITY
            };
            let (p50, p99) = (below(0.5), below(0.99));
            let mean = sum / count as f64;
            let rate = count as f64 / seconds;
            println!(
                "  {name:<28} n={count:<7} ({rate:.0}/s) mean={mean:.5} p50<={p50} p99<={p99} total={sum:.0}"
            );
        }
    }
}

#[derive(QueryableByName)]
struct Sizes {
    #[diesel(sql_type = BigInt)]
    largest: i64,
    #[diesel(sql_type = BigInt)]
    mean: i64,
    #[diesel(sql_type = BigInt)]
    night: i64,
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "takes minutes; see the top of the file"]
async fn many_games_at_once() {
    // What goes wrong on the server is said, not only counted.
    let _ = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::WARN)
        .try_init();
    // Each export holds only what happened since the one before.
    let exporter = InMemoryMetricExporterBuilder::new()
        .with_temporality(Temporality::Delta)
        .build();
    // Exported when asked, not once a minute, so one export holds the games.
    let reader = PeriodicReader::builder(exporter.clone())
        .with_interval(Duration::from_secs(24 * 60 * 60))
        .build();
    let provider = SdkMeterProvider::builder().with_reader(reader).build();
    global::set_meter_provider(provider.clone());

    let settings = Arc::new(Settings::read());
    let connections = settings.connections.to_string();
    let threads = settings.threads.to_string();
    let app = match &settings.outside {
        Some(url) => TestApp::outside(url),
        None => {
            TestApp::start_with(&[
                ("LOTS_DATABASE_CONNECTIONS", &connections),
                ("LOTS_TEST_THREADS", &threads),
            ])
            .await
        }
    };
    let seen = Shared::default();
    let ready = Arc::new(Barrier::new(settings.games + 1));
    let others = Arc::new(Mutex::new(JoinSet::new()));
    let mut games = JoinSet::new();
    let run = Run {
        settings: settings.clone(),
        seen: seen.clone(),
        ready: ready.clone(),
        others: others.clone(),
        setting_up: Arc::new(Semaphore::new(10)),
    };
    let setting_up = Instant::now();
    let mut conn = app.db().await;
    // One client for every browser, so that they share a few connections. Each
    // connection takes a port, and a whole run in one process has only 16,384.
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    for number in 0..settings.games {
        let storyteller = app
            .signed_in_on(&mut conn, &format!("Storyteller {number}"))
            .await
            .sharing(&client);
        // Everyone has an account of their own, as people do. One account
        // entering many sessions soon meets the hourly limit.
        let mut players = Vec::new();
        for at in 0..settings.players {
            players.push(
                app.signed_in_on(&mut conn, &format!("Player {number}.{}", at + 1))
                    .await
                    .sharing(&client),
            );
        }
        let mut spectators = Vec::new();
        for at in 0..settings.spectators {
            spectators.push(
                app.signed_in_on(&mut conn, &format!("Spectator {number}.{}", at + 1))
                    .await
                    .sharing(&client),
            );
        }
        let people = People {
            players,
            spectators,
        };
        games.spawn(game(number, storyteller, people, run.clone()));
    }
    // A game that fails while being set up never reaches the barrier.
    tokio::select! {
        _ = ready.wait() => {}
        Some(failed) = games.join_next() => {
            others.lock().unwrap().abort_all();
            panic!("a game ended before they all began: {failed:?}");
        }
    }
    println!("set up in {:.1}s", setting_up.elapsed().as_secs_f64());
    // Only the games count, not setting them up.
    note(&seen, |seen| *seen = Seen::default());
    provider.force_flush().unwrap();
    exporter.reset();
    let playing = Instant::now();
    // How busy the database connections were, looked at ten times a second:
    // the most busy, the most waiting, and how many looks found someone waiting.
    let pool = Arc::new(Mutex::new((0, 0, 0, 0)));
    let looker = app.web_here().map(|web| {
        let (db, looking) = (web.db.clone(), pool.clone());
        tokio::spawn(async move {
            loop {
                let status = db.status();
                {
                    let mut seen = looking.lock().unwrap();
                    seen.0 = seen.0.max(status.size - status.available);
                    seen.1 = seen.1.max(status.waiting);
                    seen.2 += usize::from(status.waiting > 0);
                    seen.3 += 1;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        })
    });
    // A server on its own: its processor use in percent of one, and its
    // memory in KB, once a second.
    let usage = Arc::new(Mutex::new(Vec::<(f64, u64)>::new()));
    let watcher = settings.pid.clone().map(|pid| {
        let noting = usage.clone();
        tokio::spawn(async move {
            loop {
                let asked = pid.clone();
                let ps = tokio::task::spawn_blocking(move || {
                    std::process::Command::new("ps")
                        .args(["-o", "%cpu=,rss=", "-p", &asked])
                        .output()
                })
                .await
                .unwrap();
                if let Ok(ps) = ps {
                    let text = String::from_utf8_lossy(&ps.stdout);
                    let mut words = text.split_whitespace();
                    if let (Some(Ok(cpu)), Some(Ok(rss))) = (
                        words.next().map(str::parse::<f64>),
                        words.next().map(str::parse::<u64>),
                    ) {
                        noting.lock().unwrap().push((cpu, rss));
                    }
                }
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        })
    });
    let finished = games.join_all().await;
    let seconds = playing.elapsed().as_secs_f64();
    others.lock().unwrap().abort_all();
    for task in looker.iter().chain(&watcher) {
        task.abort();
    }
    provider.force_flush().unwrap();

    let windows = settings.games * (1 + settings.players + settings.spectators);
    println!(
        "\n{} games of {} players and {} spectators ({windows} connections), {} days each, moves up to {}ms apart",
        settings.games, settings.players, settings.spectators, settings.days, settings.pace
    );
    match &settings.outside {
        Some(url) => println!("server: on its own at {url}"),
        None => println!(
            "server: {} threads, {} database connections",
            settings.threads, settings.connections
        ),
    }
    println!(
        "played for {seconds:.1}s, {} games finished",
        finished.len()
    );
    let seen = std::mem::take(&mut *seen.lock().unwrap());
    let answers = seen.answers.iter().map(|took| took.as_secs_f64() * 1000.0);
    let count = seen.answers.len();
    println!(
        "\nIn the browsers ({:.0} answers a second):",
        count as f64 / seconds
    );
    spread("answer to a move", answers.collect(), "ms");
    let hands = seen.hands.iter().map(|took| took.as_secs_f64() * 1000.0);
    spread("answer to a raised hand", hands.collect(), "ms");
    spread(
        "change reaching a spectator",
        seen.lags.iter().map(|lag| *lag as f64).collect(),
        "ms",
    );
    println!(
        "  unanswered {}, cut off {}, closed {}",
        seen.unanswered, seen.cut_off, seen.closed
    );
    for (code, times) in &seen.codes {
        println!("  closed with {code}: {times}x");
    }
    for (reason, times) in &seen.refused {
        println!("  refused {times}x: {reason}");
    }

    println!("\nOn the server:");
    if looker.is_some() {
        let (busiest, most_waiting, waited, looks) = *pool.lock().unwrap();
        println!(
            "  database connections: {busiest} of {} busy at most, {most_waiting} tasks waiting at most, someone waiting in {waited} of {looks} looks",
            settings.connections
        );
    }
    let usage = std::mem::take(&mut *usage.lock().unwrap());
    if !usage.is_empty() {
        let cpu: Vec<f64> = usage.iter().map(|(cpu, _)| *cpu).collect();
        let mean = cpu.iter().sum::<f64>() / cpu.len() as f64;
        let most = cpu.iter().copied().fold(0.0, f64::max);
        let memory = usage.iter().map(|(_, rss)| *rss).max().unwrap_or(0);
        println!(
            "  processor: {mean:.0}% of one on average, {most:.0}% at most; memory: {} MB at most",
            memory / 1024
        );
    }
    if let Some(metrics) = exporter.get_finished_metrics().unwrap().last() {
        server_report(metrics, seconds);
    }
    let sizes: Sizes = diesel::sql_query(
        "SELECT coalesce(max(octet_length(state)), 0)::bigint AS largest,
                coalesce(avg(octet_length(state)), 0)::bigint AS mean,
                coalesce(max(octet_length(night_messages::text)), 0)::bigint AS night
           FROM sessions",
    )
    .get_result(&mut app.db().await)
    .await
    .unwrap();
    println!(
        "  saved sessions: {} bytes on average, {} at most, night messages {} at most",
        sizes.mean, sizes.largest, sizes.night
    );
    assert_eq!(seen.unanswered + seen.cut_off, 0, "every move was answered");
    assert_eq!(seen.closed, 0, "nobody was let go of");
}
