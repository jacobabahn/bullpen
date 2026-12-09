use super::super::{lay, render, Canvas, Cut, Grid, Laid, Sheet};
use crate::app::testing::Scratch;
use crate::image::font::Fonts;
use crate::image::pieces;
use crate::image::Theme;
use crate::model::testing::{json, sub, task, transcript, working};
use crate::model::{Config, Look, Task, TextSize};
use crate::ui::rows::{AgentRow, Mark, Row, Rows, TaskRow};
use crate::ui::testing::screen;
use crate::App;
use bullpen_core::chat::keeper::Keeper;

const GRID: Grid = Grid { cols: 40, cell_w: 10, cell_h: 20 };

fn canvas() -> Canvas {
    Canvas::new(GRID, TextSize::Medium, Theme::default())
}

fn working_row(agents: usize) -> TaskRow {
    TaskRow {
        id: "BP-1".into(),
        title: "A title long enough to wrap to a second line in this list".into(),
        mark: Mark::Working,
        from_backlog: false,
        flag: None,
        age: "18m".into(),
        risk: None,
        stale: false,
        selected: false,
        asked: None,
        quiet: false,
        yours: false,
        key: None,
        repo: String::new(),
        dir: String::new(),
        agents: Some(agents),
    }
}

fn line(role: &str, doing: &str) -> Row {
    Row::Agent(AgentRow { role: role.into(), doing: doing.into(), age: "4m".into(), selected: true, flag: None })
}

fn draw(r: &Rows) -> (Laid, Sheet) {
    let (c, mut fonts) = (canvas(), Fonts::builtin());
    let laid = lay(r, &c, &fonts);
    let h: u32 = laid.heights.iter().sum();
    let sheet = render(r, &laid, Cut::rows(0..r.rows.len(), h), &c, &mut fonts).unwrap();
    (laid, sheet)
}

fn ink(s: &Sheet, (x0, x1): (u32, u32), (y0, y1): (u32, u32)) -> usize {
    let w = s.pixmap.width();
    (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| s.pixmap.pixels()[(y * w + x) as usize].alpha() > 0).count()
}

#[test]
fn a_working_tasks_title_wraps_the_same_with_its_badge_in_its_ages_place_or_without() {
    let one = |n| Rows { rows: vec![Row::Task(working_row(n))], idw: 4 };
    let ((none, without), (with_laid, with)) = (draw(&one(0)), draw(&one(2)));
    assert_eq!((none.heights, none.lines), (with_laid.heights, with_laid.lines));
    let (w, line) = (without.pixmap.width(), canvas().m.line as u32);
    let cols = |s: &Sheet, x0: u32, x1: u32| -> Vec<u8> {
        (0..line).flat_map(|y| (x0..x1).map(move |x| (x, y))).map(|(x, y)| s.pixmap.pixels()[(y * w + x) as usize].alpha()).collect()
    };
    assert_eq!(cols(&without, 0, w * 3 / 4), cols(&with, 0, w * 3 / 4));
    assert_ne!(cols(&without, w * 7 / 8, w), cols(&with, w * 7 / 8, w));
}

#[test]
fn the_selected_tasks_sub_agents_are_a_line_each_one_body_line_high() {
    let r = Rows { rows: vec![Row::Task(TaskRow { selected: true, ..working_row(2) }), line("Read the code", "reading render.rs"), line("Write the docs", "")], idw: 4 };
    let (laid, s) = draw(&r);
    let c = canvas();
    assert_eq!(laid.heights[1], c.m.body_line.round() as u32);
    let y = |i: usize| (s.places[i].y, s.places[i].y + s.places[i].h);
    let right = c.right() as u32;
    assert!(ink(&s, (c.left() as u32 + 60, right - 40), y(1)) > 0);
    assert!(ink(&s, (right - 30, right), y(2)) > 0);
    let room = Rows { rows: vec![Row::Task(working_row(1)), Row::Agent(AgentRow::default())], idw: 4 };
    let (_, s) = draw(&room);
    assert_eq!(ink(&s, (0, s.pixmap.width()), y(1)), 0);
}

fn board() -> App {
    let at = (crate::model::now() - chrono::Duration::minutes(4)).to_rfc3339();
    let mut one = task("BP-1", "working").with(json!({"title": "Port the keeper"}));
    one.agents = vec![sub("Read the code", "Reading render.rs", &at), sub("Write the docs", "", &at)];
    let two = task("BP-2", "working").with(json!({"title": "Fix the watcher"}));
    let mut a = App::for_test(vec![one, two]);
    a.cfg = Config::default_for_test().with(json!({"board_bottom_gap": 0}));
    a.look = Look::Image;
    a.image = true;
    a
}

fn view_of(a: &mut App, sel: &str) -> crate::image::View {
    a.sel = Some(sel.into());
    screen(a, 40, 24);
    a.view.clone().unwrap()
}

fn agents(rows: &Rows) -> Vec<&AgentRow> {
    rows.rows.iter().filter_map(|r| if let Row::Agent(a) = r { Some(a) } else { None }).collect()
}

#[test]
fn the_list_under_the_selected_block_has_its_lines_room_so_moving_on_draws_the_block_alone() {
    let mut a = board();
    let v = view_of(&mut a, "BP-1");
    let roles: Vec<&str> = agents(&v.rows).iter().map(|r| r.role.as_str()).collect();
    assert_eq!(roles, ["Read the code", "Write the docs"]);
    assert!(agents(&v.base).iter().all(|r| r.is_room()) && agents(&v.base).len() == 2);
    let (c, fonts) = (canvas(), Fonts::builtin());
    assert!(!pieces::plan(&v, &c, &fonts, None).whole);
    a.tasks[0].agents[0].doing = "Editing keeper.rs".into();
    let changed = view_of(&mut a, "BP-1");
    assert_eq!(changed.base, v.base);
    assert_ne!(changed.rows, v.rows);
    let v = view_of(&mut a, "BP-2");
    assert!(agents(&v.rows).is_empty() && agents(&v.base).is_empty());
    assert!(matches!(&v.rows.rows[1], Row::Task(t) if t.id == "BP-1" && t.agents == Some(2)));
}

fn png_height(path: &std::path::Path) -> u32 {
    let bytes = std::fs::read(path).unwrap();
    u32::from_be_bytes(bytes[20..24].try_into().unwrap())
}

fn read(scratch: &Scratch, roles: &[&str]) -> App {
    let (dir, projects) = (scratch.0.join("repo"), scratch.0.join("projects"));
    std::fs::create_dir_all(dir.join("tasks")).unwrap();
    let t: &Task = &working("BP-1");
    let obj = serde_json::Value::Object(t.obj().clone());
    std::fs::write(dir.join("tasks/BP-1.json"), obj.to_string()).unwrap();
    transcript(&projects, roles, &(crate::model::now() - chrono::Duration::minutes(1)).to_rfc3339());
    let (tx, _rx) = std::sync::mpsc::channel();
    let mut a = App::for_repo(dir.clone(), dir, "/nonexistent".into(), tx);
    a.keeper = Keeper::new(projects.clone(), projects.join("brain"));
    a.read();
    a
}

#[test]
fn render_draws_the_selected_tasks_sub_agents_read_from_its_workers_transcript() {
    let scratch = Scratch::new("agents-render");
    let mut none = read(&scratch, &[]);
    assert!(none.tasks[0].agents.is_empty());
    let mut two = read(&scratch, &["Read the code", "Write the docs"]);
    assert_eq!(two.tasks[0].agents.len(), 2);
    for theme in [Theme::default(), Theme::light()] {
        let (a, b) = (scratch.0.join("none.png"), scratch.0.join("two.png"));
        crate::image::render_board(&mut none, 60, theme, &a).unwrap();
        crate::image::render_board(&mut two, 60, theme, &b).unwrap();
        let body = crate::image::render::Metrics::of(TextSize::Medium, 34).body_line.round() as u32;
        let more = png_height(&b) - png_height(&a);
        assert!((2 * body..3 * body).contains(&more), "{more}");
    }
}
