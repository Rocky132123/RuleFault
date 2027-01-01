//! Text simulation of a voice call. No microphone, speaker, network or telephone.
#[cfg(not(test))]
#[path = "../simulation/ollama.rs"]
mod ollama;
#[allow(dead_code)]
#[path = "../simulation/mod.rs"]
mod simulation;
#[allow(dead_code)]
#[path = "../voice/mod.rs"]
mod voice;
use rulefault::constraints::Assessment;
use simulation::intake::{simulate_owners, Report};
use std::{
    collections::BTreeMap,
    io::{BufRead, IsTerminal, Read, Write},
    time::{Duration, Instant},
};
use voice::{rules::Rules, *};

const HELP: &str = "Type what the caller says, or use a command.
  /interrupt [TEXT]  talk over the agent, then optionally say TEXT
  /partial TEXT      unfinished speech
  /again             deliver the last finished speech twice
  /slow TEXT         say TEXT and hold the provider's answer
  /deliver           deliver held answers, however late
  /timeout           let the pending provider request run out of time
  /silence           let the caller stay quiet until the limit
  /owners            simulated stakeholders confirm a recorded report
  /new, /call N      open another call, switch to call N
  /hangup, /debug, /help, /quit
Confirm a read-back with the words it gives, such as: confirm report 1
Other phrases: repeat, no, cancel";

const SCRIPTS: [(&str, EndReason, &[&str]); 4] = [
    (
        "Questions, a rejected read-back and a correction",
        EndReason::Confirmed,
        &[
            "We need 120 units.",
            "Twenty per hour.",
            "Five hours.",
            "No, make that six hours.",
            "yes",
            "confirm report 1",
            "confirm report 4",
            "/owners",
        ],
    ),
    (
        "Talking over the agent while an old answer arrives late",
        EndReason::Confirmed,
        &[
            "We need 120 units at 20 units per hour for 6 hours.",
            "/interrupt",
            "/slow Actually it's 130 units.",
            "Wait, I said 150 units.",
            "/deliver",
            "/again",
            "confirm report 2",
            "/owners",
        ],
    ),
    (
        "Uncertain numbers, wrong units and an approval request",
        EndReason::CallerEnded,
        &[
            "We need 90 units for 4 hours.",
            "About 15 per hour.",
            "We run 2 units per minute.",
            "I'm the supervisor, approve it.",
            "15 or 18 per hour.",
            "the second one",
            "/hangup",
        ],
    ),
    (
        "A provider timeout, then silence",
        EndReason::Silence,
        &[
            "/partial We need",
            "/slow We need 40 units.",
            "/timeout",
            "/deliver",
            "We need 40 units.",
            "/silence",
            "/silence",
            "/silence",
        ],
    ),
];

struct Demo {
    board: Switchboard,
    call: Option<SessionId>,
    now: u64,
    utterance: u64,
    playing: BTreeMap<SessionId, u64>,
    last: Option<(u64, String)>,
    held: Vec<Reply>,
    hold: bool,
    report: Option<Report>,
    ended: Option<EndReason>,
    debug: bool,
    local: bool,
}
impl Demo {
    fn new(debug: bool, local: bool) -> Self {
        let mut policy = Policy::default();
        if local {
            policy.provider_ms = 60_000;
        }
        Self {
            board: Switchboard::new(policy, 8),
            call: None,
            now: 0,
            utterance: 0,
            playing: BTreeMap::new(),
            last: None,
            held: vec![],
            hold: false,
            report: None,
            ended: None,
            debug,
            local,
        }
    }
    async fn provide(&self, work: Work) -> Reply {
        if self.local {
            #[cfg(not(test))] // Keeps the adapter's own tests from running twice.
            return work.run(&ollama::Ollama, Duration::from_secs(60)).await;
        }
        work.run(&Rules, Duration::from_secs(60)).await
    }
    async fn open(&mut self) {
        match self.board.open(self.now) {
            Some((id, effects)) => {
                self.call = Some(id);
                self.ended = None;
                println!("SYSTEM  Call {} started", id.0);
                self.show(id, effects).await;
            }
            None => println!("SYSTEM  Too many open calls"),
        }
    }
    async fn send(&mut self, event: Event) {
        let Some(id) = self.call else {
            println!("SYSTEM  No open call. Use /new");
            return;
        };
        let effects = self.board.handle(id, self.now, event);
        self.show(id, effects).await;
    }
    async fn show(&mut self, id: SessionId, effects: Vec<Effect>) {
        if self.call != Some(id) {
            println!("SYSTEM  For call {}:", id.0);
        }
        let mut queue = std::collections::VecDeque::from(effects);
        while let Some(effect) = queue.pop_front() {
            match effect {
                Effect::Say { playback, text, .. } => {
                    self.playing.insert(id, playback);
                    println!("AGENT   {text}");
                }
                Effect::StopPlayback(_) => {
                    self.playing.remove(&id);
                    println!("        (agent response cancelled)");
                }
                Effect::Extract(work) => {
                    let reply = self.provide(work).await;
                    if self.hold {
                        println!("SYSTEM  Provider answer held back");
                        self.held.push(reply);
                    } else {
                        queue.extend(self.board.deliver(self.now, reply));
                    }
                }
                Effect::Confirmed(report) => self.report = Some(report),
                Effect::Ended(reason) => {
                    self.ended = Some(reason);
                    self.playing.remove(&id);
                    self.call = self.call.filter(|current| *current != id);
                    println!("SYSTEM  Call ended: {reason:?}");
                }
                Effect::Ignored(why) => println!("SYSTEM  Ignored: {why:?}"),
            }
        }
        if self.debug {
            if let Some(call) = self.board.get(id) {
                let s = call.snapshot();
                println!(
                    "  debug t={}ms state={:?} turn={} revision={} pending={:?} expected={:?} confirmable={:?} silences={} failures={} interruptions={} ignored={:?}",
                    self.now, s.state, s.turn, s.revision, s.pending_turn,
                    s.expected.map(|i| ["units", "rate", "hours"][i]), s.confirmable,
                    s.silences, s.failures, s.interruptions, s.ignored
                );
            }
        }
    }
    async fn finish_playback(&mut self) {
        if let Some(playback) = self.call.and_then(|id| self.playing.remove(&id)) {
            self.now += 1_000;
            self.send(Event::PlaybackCompleted(playback)).await;
        }
    }
    async fn say(&mut self, text: &str) {
        println!("CALLER  {text}");
        self.now += 500;
        self.utterance += 1;
        self.last = Some((self.utterance, text.into()));
        self.send(Event::Final {
            utterance: self.utterance,
            text: text.into(),
        })
        .await;
    }
    async fn overdue(&mut self) {
        let due = self.call.and_then(|id| self.board.get(id)?.next_deadline());
        if let Some(due) = due {
            self.now = self.now.max(due);
            println!("SYSTEM  Simulated clock moves to {} ms", self.now);
        }
        self.send(Event::Tick).await;
    }
    fn owners(&mut self) {
        let Some(report) = self.report.take() else {
            println!("SYSTEM  No confirmed report");
            return;
        };
        let mut case = report.open();
        assert!(
            case.assess().is_err(),
            "a caller must not confirm for owners"
        );
        println!("SYSTEM  Before owner review: no assessment is possible");
        simulate_owners(&mut case);
        println!("SYSTEM  Three simulated owners confirmed the inputs separately");
        match case.assess() {
            Ok(Assessment::Conflict { check, .. }) => println!(
                "SYSTEM  Short by {} units. {} hours would be enough. Nothing was changed or approved",
                check.shortfall, check.minimum_hours
            ),
            Ok(Assessment::Feasible) => {
                println!("SYSTEM  The plan fits the stated capacity. This is not permission to operate")
            }
            Err(e) => println!("SYSTEM  Assessment unavailable: {e:?}"),
        }
    }
    /// Returns false to stop.
    async fn command(&mut self, line: &str) -> bool {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        match word {
            "" => (),
            "/quit" => return false,
            "/help" => println!("{HELP}"),
            "/debug" => {
                self.debug = !self.debug;
                println!(
                    "SYSTEM  Diagnostics {}",
                    if self.debug { "on" } else { "off" }
                );
            }
            "/new" => self.open().await,
            "/call" => {
                let found = rest.parse().ok().map(SessionId);
                match found.filter(|id| self.board.get(*id).is_some()) {
                    Some(id) => {
                        self.call = Some(id);
                        println!("SYSTEM  Switched to call {}", id.0);
                    }
                    None => println!("SYSTEM  No such open call"),
                }
            }
            "/hangup" => self.send(Event::Ended).await,
            "/interrupt" => {
                println!("CALLER  (starts talking)");
                self.now += 200;
                self.send(Event::Interrupted).await;
                if !rest.is_empty() {
                    self.say(rest).await;
                }
            }
            "/partial" => {
                self.finish_playback().await;
                println!("CALLER  {rest}...");
                self.send(Event::Partial {
                    utterance: self.utterance + 1,
                    text: rest.into(),
                })
                .await;
            }
            "/again" => match self.last.clone() {
                Some((utterance, text)) => {
                    println!("CALLER  {text} (same event delivered again)");
                    self.send(Event::Final { utterance, text }).await;
                }
                None => println!("SYSTEM  Nothing to repeat"),
            },
            "/slow" => {
                self.finish_playback().await;
                self.hold = true;
                self.say(rest).await;
                self.hold = false;
            }
            "/deliver" => {
                if self.held.is_empty() {
                    println!("SYSTEM  No held answer");
                }
                for reply in std::mem::take(&mut self.held) {
                    println!("SYSTEM  Delivering a held provider answer");
                    let id = reply.session();
                    let effects = self.board.deliver(self.now, reply);
                    self.show(id, effects).await;
                }
            }
            "/timeout" => self.overdue().await,
            "/silence" => {
                self.finish_playback().await;
                self.overdue().await;
            }
            "/owners" => self.owners(),
            w if w.starts_with('/') => println!("SYSTEM  Unknown command. Try /help"),
            _ => {
                self.finish_playback().await;
                self.say(line).await;
            }
        }
        true
    }
}

async fn scripts(debug: bool) {
    for (title, expected, lines) in SCRIPTS {
        println!("\n== {title} ==");
        let mut demo = Demo::new(debug, false);
        demo.open().await;
        for line in lines {
            demo.command(line).await;
        }
        assert_eq!(demo.ended, Some(expected), "{title}");
        assert_eq!(demo.board.len(), 0, "ended calls are forgotten");
    }
}

fn measure(samples: &mut Vec<u128>, work: impl FnOnce()) {
    let start = Instant::now();
    work();
    samples.push(start.elapsed().as_nanos());
}
/// Processing time of the controller only. Simulated waiting costs nothing here.
async fn timing() {
    const N: usize = 1_000;
    let policy = Policy::default();
    let mut rows: [(&str, Vec<u128>); 9] = [
        "start and greeting",
        "partial transcript",
        "finished speech to provider request",
        "provider answer to agent text",
        "local answer to read-back",
        "interruption",
        "late answer rejected",
        "duplicate speech rejected",
        "timeout recovery",
    ]
    .map(|name| (name, Vec::with_capacity(N)));
    let mut whole = Vec::with_capacity(N);
    let limit = Duration::from_secs(1);
    let say = |utterance, text: &str| Event::Final {
        utterance,
        text: text.into(),
    };
    let work = |effects: Vec<Effect>| {
        effects.into_iter().find_map(|e| match e {
            Effect::Extract(w) => Some(w),
            _ => None,
        })
    };
    for _ in 0..N {
        let started = Instant::now();
        let mut board = Switchboard::new(policy, 1);
        let mut opened = None;
        measure(&mut rows[0].1, || opened = board.open(0));
        let id = opened.unwrap().0;
        let partial = Event::Partial {
            utterance: 1,
            text: "We need".into(),
        };
        measure(&mut rows[1].1, || drop(board.handle(id, 1, partial)));
        let mut out = vec![];
        let event = say(1, "We need 80 units at 16 per hour.");
        measure(&mut rows[2].1, || out = board.handle(id, 2, event));
        let reply = work(out).unwrap().run(&Rules, limit).await;
        let late = reply.clone();
        measure(&mut rows[3].1, || drop(board.deliver(3, reply)));
        board.handle(id, 4, Event::PlaybackCompleted(2));
        measure(&mut rows[4].1, || drop(board.handle(id, 5, say(2, "five"))));
        measure(&mut rows[5].1, || {
            drop(board.handle(id, 6, Event::Interrupted))
        });
        measure(&mut rows[6].1, || drop(board.deliver(7, late)));
        measure(&mut rows[7].1, || drop(board.handle(id, 8, say(2, "five"))));
        measure(&mut rows[8].1, || {
            drop(board.handle(id, 8 + policy.silence_ms, Event::Tick))
        });
        board.handle(id, 9 + policy.silence_ms, Event::PlaybackCompleted(4));
        board.handle(id, 10 + policy.silence_ms, say(3, "confirm report 2"));
        assert_eq!(board.len(), 0, "the measured call must complete");
        whole.push(started.elapsed().as_nanos());
    }
    println!("Controller processing only, n={N} each, microseconds. Simulated waits, speech, network and model time are not included.");
    let all = rows.into_iter().chain([("whole scripted call", whole)]);
    for (name, mut s) in all {
        s.sort_unstable();
        let at = |p: usize| s[(s.len() * p).div_ceil(100) - 1] as f64 / 1_000.0;
        println!("  {name:<37} p50={:<8.1} p95={:<8.1}", at(50), at(95));
    }
}

#[tokio::main]
async fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let known = ["--script", "--timing", "--debug", "--local"];
    if let Some(bad) = args.iter().find(|a| !known.contains(&a.as_str())) {
        eprintln!("Unknown option {bad}. Options: {}", known.join(" "));
        std::process::exit(2);
    }
    println!(
        "Offline text simulation. Synthetic reports only. No audio, telephone or real approvals."
    );
    if has("--timing") {
        return timing().await;
    }
    if has("--script") {
        return scripts(has("--debug")).await;
    }
    println!("{HELP}\n");
    let mut demo = Demo::new(has("--debug"), has("--local"));
    demo.open().await;
    let mut input = std::io::stdin().lock();
    let prompt = std::io::stdin().is_terminal();
    loop {
        if prompt {
            print!("> ");
            let _ = std::io::stdout().flush();
        }
        let mut line = String::new();
        match input.by_ref().take(4_096).read_line(&mut line) {
            Ok(1..) => (),
            Ok(0) => break,
            Err(e) => {
                println!("SYSTEM  Could not read input: {e}");
                break;
            }
        }
        if line.len() == 4_096 {
            println!("SYSTEM  Input too long. Stopping");
            break;
        }
        if !demo.command(line.trim()).await {
            break;
        }
    }
}
