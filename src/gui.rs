//! Seatbelt's window, on its own or as a section of Patina: every fact with what it means, and for the
//! selected one where it is changed and the way to the app that knows more. Asking macOS's tools runs on
//! a thread of its own, so the window never waits; nothing here changes a setting.

use crate::menu::{Menu, MenuItem};
use crate::{Fact, State};
use eframe::egui;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

const LOOK_KEY: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::R);

/// A request for another app of the suite. Embedded, Patina answers it; on its own, Seatbelt has no
/// sibling to open, and shows where to look.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Link {
    /// A search in Ignition: does this app start by itself?
    Startup(String),
    /// A search in Relay: who is connected?
    Network(String),
}

/// One thing the user can do with a fact: the inspector's buttons and the Fact menu are built from
/// the same list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Link(Link),
    /// Opens System Settings, at its front page: the fact says where to go from there.
    OpenSettings,
    Copy(String),
}

/// The headings of the list, in order, with the facts under each.
const GROUPS: [(&str, &[&str]); 3] = [
    (
        "Protection",
        &[
            "filevault",
            "firewall",
            "stealth",
            "gatekeeper",
            "sip",
            "auto_updates",
            "security_responses",
        ],
    ),
    (
        "Ways in",
        &[
            "remote_login",
            "screen_sharing",
            "file_sharing",
            "remote_events",
            "remote_tools",
        ],
    ),
    ("Accounts", &["guest", "auto_login", "admins"]),
];

/// What Relay calls the port a way in listens on.
fn port_name(id: &str) -> Option<&'static str> {
    match id {
        "remote_login" => Some("ssh"),
        "screen_sharing" => Some("vnc"),
        "file_sharing" => Some("smb"),
        _ => None,
    }
}

/// On, off or not known, in words: a color would be a verdict, and "on" is not "good".
pub fn state_word(state: State) -> &'static str {
    match state {
        State::On => "On",
        State::Off => "Off",
        State::Unknown => "Unknown",
    }
}

/// The actions a fact offers, in the order shown. `tools` are the remote-control apps found. Plain,
/// so it is tested.
pub fn actions_for(fact: &Fact, tools: &[&str]) -> Vec<(String, Action)> {
    let mut out = Vec::new();
    // Macs turn System Integrity Protection off from Recovery, and an app is no setting.
    if !matches!(fact.id, "sip" | "remote_tools") {
        out.push(("Open System Settings".to_string(), Action::OpenSettings));
    }
    // Only a way in that is on can have someone connected to it.
    if fact.state == State::On
        && let Some(port) = port_name(fact.id)
    {
        out.push((
            "Show in Relay".to_string(),
            Action::Link(Link::Network(port.to_string())),
        ));
    }
    if fact.id == "remote_tools" {
        for tool in tools {
            out.push((
                format!("Show {tool} in Ignition"),
                Action::Link(Link::Startup(tool.to_string())),
            ));
            out.push((
                format!("Show {tool} in Relay"),
                Action::Link(Link::Network(tool.to_string())),
            ));
        }
    }
    out.push((
        "Copy".to_string(),
        Action::Copy(format!(
            "{}: {}. {}",
            fact.name,
            state_word(fact.state),
            fact.says
        )),
    ));
    out
}

/// One line of the list.
#[derive(Debug, PartialEq)]
pub enum Row<'a> {
    Heading(&'static str),
    Fact(&'a Fact),
}

/// The list for this search, each group under its heading; a group with nothing to show is left out.
pub fn rows<'a>(facts: &'a [Fact], query: &str) -> Vec<Row<'a>> {
    let q = query.trim().to_lowercase();
    let shown = |f: &Fact| {
        q.is_empty()
            || [f.name, f.says.as_str(), f.settings, state_word(f.state)]
                .iter()
                .any(|text| text.to_lowercase().contains(&q))
    };
    let mut out = Vec::new();
    for (heading, ids) in GROUPS {
        let mut under = facts
            .iter()
            .filter(|f| ids.contains(&f.id) && shown(f))
            .peekable();
        if under.peek().is_some() {
            out.push(Row::Heading(heading));
            out.extend(under.map(Row::Fact));
        }
    }
    out
}

/// "15 facts · 2 could not be read": a count of what was asked, never a total of what is good.
pub fn status(facts: &[Fact]) -> String {
    let unread = facts.iter().filter(|f| f.state == State::Unknown).count();
    let mut text = format!("{} facts", facts.len());
    if unread > 0 {
        text.push_str(&format!(" · {unread} could not be read"));
    }
    text
}

struct Read {
    facts: Vec<Fact>,
    tools: Vec<&'static str>,
}

pub struct App {
    embedded: bool,
    tx: Sender<Read>,
    rx: Receiver<Read>,
    facts: Vec<Fact>,
    tools: Vec<&'static str>,
    looking: bool,
    looked_at: Option<Instant>,
    /// By id, so it stays on the same fact when the list is read again or filtered.
    selected: Option<&'static str>,
    query: String,
    links: Vec<Link>,
    /// On its own, the last link asked for: there is no sibling app to open.
    note: Option<String>,
    wake: egui::Context,
}

impl App {
    /// For use inside another window (the Patina suite): links go to the host through `take_links`.
    pub fn embedded(ctx: &egui::Context) -> Self {
        Self::new(ctx, true)
    }

    fn new(ctx: &egui::Context, embedded: bool) -> Self {
        let (tx, rx) = channel();
        App {
            embedded,
            tx,
            rx,
            facts: Vec::new(),
            tools: Vec::new(),
            looking: false,
            looked_at: None,
            selected: None,
            query: String::new(),
            links: Vec::new(),
            note: None,
            wake: ctx.clone(),
        }
    }

    /// The requests for other apps raised since the last call.
    pub fn take_links(&mut self) -> Vec<Link> {
        std::mem::take(&mut self.links)
    }

    /// Search the facts for this text.
    pub fn show_search(&mut self, text: &str) {
        self.query = text.to_string();
    }

    /// Ask macOS's tools again, on a thread of its own.
    fn look(&mut self) {
        if self.looking {
            return;
        }
        self.looking = true;
        let (tx, wake) = (self.tx.clone(), self.wake.clone());
        std::thread::spawn(move || {
            let apps = crate::installed_apps();
            let _ = tx.send(Read {
                facts: crate::facts(&crate::run_tool, &apps),
                tools: crate::remote_tools(&apps),
            });
            wake.request_repaint();
        });
    }

    fn show(&mut self, read: Read) {
        self.facts = read.facts;
        self.tools = read.tools;
        self.looking = false;
        self.looked_at = Some(Instant::now());
    }

    /// Background work for every frame: the first look happens when the section is first shown.
    pub fn logic(&mut self, ctx: &egui::Context, active: bool) {
        while let Ok(read) = self.rx.try_recv() {
            self.show(read);
        }
        if active {
            if self.looked_at.is_none() || ctx.input_mut(|i| i.consume_shortcut(&LOOK_KEY)) {
                self.look();
            }
            // "read 12 s ago" keeps counting without being touched.
            ctx.request_repaint_after(Duration::from_secs(1));
        }
    }

    /// The selected fact, while the search shows it.
    fn selected(&self) -> Option<&Fact> {
        let id = self.selected?;
        rows(&self.facts, &self.query)
            .into_iter()
            .find_map(|row| match row {
                Row::Fact(f) if f.id == id => Some(f),
                _ => None,
            })
    }

    /// The menus for the state the app is in now; Patina shows them while Seatbelt is on screen.
    pub fn menus(&self) -> Vec<Menu> {
        let item = MenuItem::action;
        let fact = match self.selected() {
            Some(f) => actions_for(f, &self.tools)
                .iter()
                .enumerate()
                .map(|(i, (label, _))| item(&format!("fact.{i}"), label))
                .collect(),
            None => vec![item("fact.none", "Select a Fact").enabled(false)],
        };
        vec![
            Menu {
                title: "File".into(),
                items: vec![
                    item("file.look", "Look Again")
                        .shortcut(LOOK_KEY)
                        .enabled(!self.looking),
                ],
            },
            Menu {
                title: "Fact".into(),
                items: fact,
            },
        ]
    }

    pub fn menu_action(&mut self, ctx: &egui::Context, id: &str) {
        if id == "file.look" {
            self.look();
        } else if let Some(i) = id
            .strip_prefix("fact.")
            .and_then(|i| i.parse::<usize>().ok())
            && let Some((_, action)) = self
                .selected()
                .and_then(|f| actions_for(f, &self.tools).into_iter().nth(i))
        {
            self.apply(ctx, action);
        }
    }

    fn apply(&mut self, ctx: &egui::Context, action: Action) {
        match action {
            Action::Copy(text) => ctx.copy_text(text),
            Action::OpenSettings => open_settings(),
            Action::Link(link) if self.embedded => self.links.push(link),
            Action::Link(link) => {
                self.note = Some(match link {
                    Link::Startup(name) => format!("In Ignition: search for \"{name}\""),
                    Link::Network(name) => format!("In Relay: search for \"{name}\""),
                });
            }
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let mut todo = None;
        self.top_bar(ui);
        self.status_bar(ui);
        self.inspector(ui, &mut todo);
        egui::CentralPanel::default().show(ui, |ui| self.table(ui));
        if let Some(action) = todo {
            self.apply(&ctx, action);
        }
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("seatbelt-top").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.query)
                        .hint_text("Search facts")
                        .desired_width(240.0),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(!self.looking, egui::Button::new("Look Again"))
                        .on_hover_text("Ask macOS again (⌘R)")
                        .clicked()
                    {
                        self.look();
                    }
                    if self.looking {
                        ui.spinner();
                    }
                });
            });
        });
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("seatbelt-status").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.weak(match self.looked_at {
                    None => "Asking macOS…".to_string(),
                    Some(at) => format!(
                        "{} · read {} ago · on is not good and off is not bad: the sentence says which",
                        status(&self.facts),
                        ago(at.elapsed())
                    ),
                });
                if let Some(note) = &self.note {
                    ui.label(note);
                }
            });
        });
    }

    fn inspector(&self, ui: &mut egui::Ui, todo: &mut Option<Action>) {
        let Some(f) = self.selected() else {
            return;
        };
        egui::Panel::right("seatbelt-inspector")
            .resizable(true)
            .min_size(260.0)
            .default_size(320.0)
            .show(ui, |ui| {
                ui.heading(f.name);
                ui.label(state_word(f.state));
                ui.add_space(4.0);
                ui.label(&f.says);
                ui.add_space(6.0);
                ui.weak("Where it is changed");
                ui.label(f.settings);
                ui.add_space(8.0);
                for (label, action) in actions_for(f, &self.tools) {
                    if ui.button(label).clicked() {
                        *todo = Some(action);
                    }
                }
            });
    }

    fn table(&mut self, ui: &mut egui::Ui) {
        let rows = rows(&self.facts, &self.query);
        if rows.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.weak(if self.looked_at.is_none() {
                    "Asking macOS…"
                } else {
                    "No fact matches this search."
                });
            });
            return;
        }
        use egui_extras::{Column, TableBuilder};
        // A click anywhere on a row selects it; selectable text would take the click instead.
        ui.style_mut().interaction.selectable_labels = false;
        let mut clicked = None;
        TableBuilder::new(ui)
            .sense(egui::Sense::click())
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            .column(Column::auto().at_least(230.0))
            .column(Column::auto().at_least(70.0))
            .column(Column::remainder().clip(true))
            .header(22.0, |mut h| {
                for title in ["Fact", "State", "What it means"] {
                    h.col(|ui| {
                        ui.strong(title);
                    });
                }
            })
            .body(|body| {
                body.rows(26.0, rows.len(), |mut row| match &rows[row.index()] {
                    Row::Heading(text) => {
                        // Nothing to select here.
                        row.set_hovered(false);
                        row.col(|ui| {
                            ui.strong(*text);
                        });
                        row.col(|_| {});
                        row.col(|_| {});
                    }
                    Row::Fact(f) => {
                        row.set_selected(self.selected == Some(f.id));
                        row.col(|ui| {
                            ui.label(f.name);
                        });
                        row.col(|ui| {
                            match f.state {
                                State::Unknown => ui.weak(state_word(f.state)),
                                known => ui.strong(state_word(known)),
                            };
                        });
                        row.col(|ui| {
                            ui.add(egui::Label::new(&f.says).truncate());
                        });
                        if row.response().clicked() {
                            clicked = Some(f.id);
                        }
                    }
                });
            });
        if let Some(id) = clicked {
            self.selected = (self.selected != Some(id)).then_some(id);
        }
    }
}

/// Brings System Settings to the front. Its pages have no documented address, so the fact names the
/// way there.
#[cfg(target_os = "macos")]
fn open_settings() {
    if let Ok(mut child) = std::process::Command::new("/usr/bin/open")
        .args(["-b", "com.apple.systempreferences"])
        .spawn()
    {
        std::thread::spawn(move || child.wait());
    }
}

#[cfg(not(target_os = "macos"))]
fn open_settings() {}

fn ago(d: Duration) -> String {
    match d.as_secs() {
        s @ 0..60 => format!("{s} s"),
        s @ 60..3600 => format!("{} min", s / 60),
        s => format!("{} h", s / 3600),
    }
}

/// Seatbelt in a window of its own.
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Seatbelt")
            .with_inner_size([1100.0, 680.0])
            .with_min_inner_size([700.0, 400.0])
            .with_app_id("seatbelt")
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/seatbelt.png"))
                    .expect("bundled icon is a valid png"),
            ),
        ..Default::default()
    };
    eframe::run_native(
        "Seatbelt",
        opts,
        Box::new(|cc| {
            Ok(Box::new(Window(
                App::new(&cc.egui_ctx, false),
                Suite::default(),
            )))
        }),
    )?;
    Ok(())
}

/// The app as the only thing in its own window, with the way to the rest of the suite.
struct Window(App, Suite);

/// Whether the suite window is open, and the bundles found when it opened.
#[derive(Default)]
struct Suite {
    open: bool,
    found: Option<Vec<Option<std::path::PathBuf>>>,
}

impl eframe::App for Window {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.0.logic(ctx, true);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        crate::suite::strip(ui, &mut self.1.open);
        self.0.ui(ui);
        let ctx = ui.ctx().clone();
        crate::suite::window(&ctx, &mut self.1.open, "Seatbelt", &mut self.1.found);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::ids;

    /// Every fact, as a machine without macOS's tools gives them.
    fn unknown() -> Vec<Fact> {
        crate::facts(&|_, _| None, &[])
    }

    fn fact(id: &'static str, state: State) -> Fact {
        let mut f = unknown().into_iter().find(|f| f.id == id).expect(id);
        f.state = state;
        f
    }

    fn labels(f: &Fact, tools: &[&str]) -> Vec<String> {
        actions_for(f, tools).into_iter().map(|(l, _)| l).collect()
    }

    fn app(embedded: bool) -> App {
        let mut app = App::new(&egui::Context::default(), embedded);
        app.show(Read {
            facts: vec![
                fact("remote_login", State::On),
                fact("filevault", State::Off),
            ],
            tools: Vec::new(),
        });
        app
    }

    #[test]
    fn every_fact_is_under_one_heading() {
        for f in unknown() {
            let under = GROUPS.iter().filter(|(_, ids)| ids.contains(&f.id)).count();
            assert_eq!(under, 1, "{}", f.id);
        }
        let named: usize = GROUPS.iter().map(|(_, ids)| ids.len()).sum();
        assert_eq!(named, unknown().len());
    }

    #[test]
    fn actions_follow_the_fact() {
        assert_eq!(
            labels(&fact("remote_login", State::On), &[]),
            ["Open System Settings", "Show in Relay", "Copy"]
        );
        // Off or not known: nobody to show.
        for state in [State::Off, State::Unknown] {
            assert_eq!(
                labels(&fact("remote_login", state), &[]),
                ["Open System Settings", "Copy"]
            );
        }
        assert_eq!(labels(&fact("sip", State::On), &[]), ["Copy"]);
        assert_eq!(
            labels(&fact("remote_tools", State::On), &["RustDesk"]),
            [
                "Show RustDesk in Ignition",
                "Show RustDesk in Relay",
                "Copy"
            ]
        );
    }

    #[test]
    fn an_unread_fact_is_never_on_or_off() {
        let f = fact("firewall", State::Unknown);
        let Some((_, Action::Copy(text))) = actions_for(&f, &[]).pop() else {
            panic!("Copy comes last");
        };
        assert_eq!(text, "Firewall: Unknown. Could not be read on this Mac.");
        // Without macOS only the names in Applications can be read.
        assert_eq!(status(&unknown()), "15 facts · 14 could not be read");
    }

    #[test]
    fn the_list_is_grouped_and_filtered() {
        let facts = unknown();
        let all = rows(&facts, "");
        assert_eq!(all.len(), facts.len() + GROUPS.len());
        assert_eq!(all[0], Row::Heading("Protection"));
        let some = rows(&facts, " SSH ");
        assert_eq!(some.len(), 2);
        assert_eq!(some[0], Row::Heading("Ways in"));
        assert!(rows(&facts, "nothing like it").is_empty());
    }

    #[test]
    fn menus_offer_the_selected_facts_actions() {
        let ctx = egui::Context::default();
        let mut app = app(true);
        assert_eq!(ids(&app.menus()), ["file.look", "fact.none"]);
        app.selected = Some("remote_login");
        assert_eq!(
            ids(&app.menus()),
            ["file.look", "fact.0", "fact.1", "fact.2"]
        );
        app.menu_action(&ctx, "fact.1");
        assert_eq!(app.take_links(), [Link::Network("ssh".into())]);
        // Filtered away: the menu offers nothing for a fact that is not on screen.
        app.show_search("FileVault");
        assert_eq!(ids(&app.menus()), ["file.look", "fact.none"]);
    }

    #[test]
    fn on_its_own_a_link_is_shown_not_raised() {
        let mut app = app(false);
        app.apply(
            &egui::Context::default(),
            Action::Link(Link::Startup("RustDesk".into())),
        );
        assert!(app.take_links().is_empty());
        assert_eq!(
            app.note.as_deref(),
            Some("In Ignition: search for \"RustDesk\"")
        );
        assert_eq!(ago(Duration::from_secs(125)), "2 min");
    }

    #[test]
    fn a_frame_draws_with_and_without_facts() {
        let ctx = egui::Context::default();
        for mut app in [App::new(&ctx, true), app(true)] {
            app.selected = Some("remote_login");
            ctx.run_ui(egui::RawInput::default(), |ui| app.ui(ui))
                .textures_delta
                .clear();
        }
    }
}
