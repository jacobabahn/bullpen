use super::*;
use crate::chat::items::{Kind, State};
use crate::chat::Transcript;
use crate::testenv::Env;

#[path = "opencode_db.rs"]
mod opencode_db;

const MAIN: &str = "ses_da3587b82ffeUeWx5J7rmVEQOS";

fn kinds(t: &Transcript) -> Vec<String> {
    let items = t.chat.items();
    items
        .iter()
        .map(|i| i.json()["kind"].as_str().unwrap().to_string())
        .collect()
}

fn read_all(db: &Path, session: &str) -> Transcript {
    let mut t = Transcript::new(session_path(db, session), Source::Recorded);
    t.read().unwrap();
    t
}

#[test]
fn a_session_reads_into_the_chat_its_screens_showed() {
    let env = Env::new();
    let db = env.dir.join("opencode.db");
    opencode_db::load(&db, MAIN);
    let t = read_all(&db, MAIN);
    let k = kinds(&t);
    assert_eq!(
        k,
        [
            "you",
            "tools",
            "said",
            "you",
            "question",
            "said",
            "you",
            "tools",
            "said",
            "you",
            "tools",
            "interrupted",
            "you",
            "tools",
            "you",
            "said",
            "you",
            "tools",
            "interrupted",
            "you",
            "question",
            "said",
            "you",
            "tools",
            "said",
            "said",
            "said",
            "news",
            "said",
            "you",
            "said",
        ]
    );
    let items = t.chat.items();
    let tools = |n: usize| match &items[n].kind {
        Kind::Tools { calls, .. } => calls.clone(),
        k => panic!("{k:?}"),
    };
    let first = tools(1);
    assert_eq!((first[0].name.as_str(), first[0].state), ("Bash", State::Done));
    assert_eq!(first[0].command, "touch made-by-oc.txt && sleep 8 && echo finished");
    assert_eq!(first[0].out.as_deref(), Some("finished"));
    let declined = tools(10);
    assert_eq!((declined[0].what.as_str(), declined[0].state), (".env", State::Failed));
    assert_eq!(declined[0].error.as_deref(), Some("The user declined this tool call"));
    let agents = tools(23);
    let roles: Vec<&str> = agents.iter().map(|c| c.what.as_str()).collect();
    assert_eq!(roles, ["Run sleep 15", "Run sleep 30"]);
    assert_eq!(
        items[14].kind,
        Kind::You {
            text: "Also, at the end, say the word BANANA.".into()
        }
    );
    assert_eq!(
        items[15].kind,
        Kind::Said {
            text: "finished\n\nBANANA".into()
        }
    );
    assert!(matches!(&items[27].kind, Kind::News { task: Some(t), .. } if t == "BP-9"));
    assert_eq!(t.chat.turns_ended(), 12);
}

#[test]
fn a_question_is_a_card_with_its_options_and_once_answered_its_answers() {
    let env = Env::new();
    let db = env.dir.join("opencode.db");
    opencode_db::load(&db, MAIN);
    let t = read_all(&db, MAIN);
    let questions: Vec<_> = t
        .chat
        .items()
        .into_iter()
        .filter_map(|i| match &i.kind {
            Kind::Question { questions, answers, .. } => Some((questions.clone(), answers.clone())),
            _ => None,
        })
        .collect();
    let (one, blue) = &questions[0];
    assert_eq!(one[0]["question"], "Which color do you prefer?");
    assert_eq!(one[0]["header"], "Preferred color");
    assert_eq!(one[0]["multiSelect"], false);
    assert_eq!(
        one[0]["options"][1],
        json!({"label": "Blue", "description": "Cool, calm color"})
    );
    assert_eq!(blue, &Some(json!({"Which color do you prefer?": "Blue"})));
    let (several, fruits) = &questions[1];
    assert_eq!(several[0]["multiSelect"], true);
    assert_eq!(fruits, &Some(json!({"Which fruits do you like?": "Apple, Cherry"})));
}

#[test]
fn a_question_not_answered_yet_is_a_card_waiting() {
    let env = Env::new();
    let db = env.dir.join("opencode.db");
    let e = opencode_db::load_upto(&db, MAIN, 5);
    let c = opencode_db::connect(&db);
    let mut asking = e["messages"][5].clone();
    asking["time"].as_object_mut().unwrap().remove("completed");
    let q = &mut asking["content"].as_array_mut().unwrap()[1];
    q["state"] = json!({"status": "running", "input": q["state"]["input"].clone()});
    opencode_db::message(&c, MAIN, 60, &asking);
    let mut t = read_all(&db, MAIN);
    let last = t.chat.items().last().unwrap().kind.clone();
    assert!(
        matches!(
            &last,
            Kind::Question {
                answers: None,
                error: None,
                ..
            }
        ),
        "{last:?}"
    );
    opencode_db::message(&c, MAIN, 60, &e["messages"][5]);
    let changed = t.read().unwrap();
    assert_eq!(changed.len(), 1, "{changed:?}");
    assert!(matches!(&changed[0].kind, Kind::Question { answers: Some(_), .. }));
}

#[test]
fn a_running_call_is_read_again_until_it_ends_and_words_wait_until_they_are_whole() {
    let env = Env::new();
    let db = env.dir.join("opencode.db");
    let e = opencode_db::load_upto(&db, MAIN, 1);
    let c = opencode_db::connect(&db);
    let mut step = e["messages"][1].clone();
    step["time"].as_object_mut().unwrap().remove("completed");
    let parts = step["content"].as_array().unwrap().clone();
    step["content"] = json!([]);
    opencode_db::message(&c, MAIN, 20, &step);
    opencode_db::part(&c, MAIN, step["id"].as_str().unwrap(), 0, &parts[0], 0);
    let mut t = read_all(&db, MAIN);
    assert_eq!(kinds(&t), ["you"]);
    let mut running = parts[1].clone();
    running["state"] = json!({"status": "pending", "input": {}});
    opencode_db::part(&c, MAIN, step["id"].as_str().unwrap(), 1, &running, 0);
    t.read().unwrap();
    let calls = |t: &Transcript| match &t.chat.items()[1].kind {
        Kind::Tools { calls, .. } => calls.clone(),
        k => panic!("{k:?}"),
    };
    assert_eq!(
        (calls(&t)[0].state, calls(&t)[0].doing.as_str()),
        (State::Running, "Running Bash")
    );
    running["state"] = json!({"status": "running", "input": parts[1]["state"]["input"].clone()});
    opencode_db::part(&c, MAIN, step["id"].as_str().unwrap(), 1, &running, 0);
    assert_eq!(t.read().unwrap().len(), 1, "its input came whole");
    assert_eq!(
        calls(&t)[0].doing,
        "Running touch made-by-oc.txt && sleep 8 && echo finished"
    );
    assert_eq!(t.read().unwrap(), vec![]);
    opencode_db::part(&c, MAIN, step["id"].as_str().unwrap(), 1, &parts[1], 0);
    let changed = t.read().unwrap();
    assert_eq!(changed.len(), 1);
    assert_eq!(calls(&t)[0].state, State::Done);
    let mut answer = e["messages"][2].clone();
    let words = answer["content"].clone();
    answer["time"].as_object_mut().unwrap().remove("completed");
    answer["content"] = json!([]);
    opencode_db::message(&c, MAIN, 30, &answer);
    opencode_db::part(&c, MAIN, answer["id"].as_str().unwrap(), 0, &words[0], 0);
    t.read().unwrap();
    assert_eq!(kinds(&t), ["you", "tools"], "a text still being written waits");
    opencode_db::message(&c, MAIN, 30, &e["messages"][2]);
    t.read().unwrap();
    assert_eq!(kinds(&t), ["you", "tools", "said"]);
    t.read().unwrap();
    assert_eq!(kinds(&t), ["you", "tools", "said"]);
}

#[test]
fn a_turn_refused_for_a_limit_says_its_error() {
    let env = Env::new();
    let db = env.dir.join("opencode.db");
    opencode_db::load(&db, "limit-free-tier");
    let t = read_all(&db, "ses_bp387pickedid000000000001");
    let items = t.chat.items();
    assert_eq!(kinds(&t), ["you", "error"]);
    assert!(matches!(&items[1].kind, Kind::Error { text } if text.starts_with("Free usage limit reached.")));
    assert_eq!(t.chat.turns_ended(), 1);
}

#[test]
fn news_a_background_command_printed_is_news_and_other_results_say_nothing() {
    let env = Env::new();
    let db = env.dir.join("opencode.db");
    let c = opencode_db::connect(&db);
    let info = json!({"id": "ses_c", "location": {"directory": "/r"}, "time": {"created": 1, "updated": 1}});
    opencode_db::session(&c, &info);
    let opening = format!("You are the bullpen coordinator for /r.\nNews follows.{GUIDE_FOLLOWS}\n\n# The guide");
    opencode_db::message(
        &c,
        "ses_c",
        1,
        &json!({"id": "m1", "type": "user", "time": {"created": 1}, "text": opening}),
    );
    let shell = "<background-result kind=\"shell\" id=\"sh_1\" state=\"completed\" command=\"bullpen news --wait\">\nbullpen · news: BP-7 is ready for review.\n  It <passed> its checks.\n\n</background-result>";
    let woke = json!({"id": "m2", "type": "synthetic", "time": {"created": 2}, "text": shell,
        "metadata": {"source": "shell", "shellID": "sh_1", "state": "completed", "exit": 0}});
    opencode_db::message(&c, "ses_c", 2, &woke);
    let other = json!({"id": "m3", "type": "synthetic", "time": {"created": 3}, "text": "<background-result kind=\"shell\">\nok\n</background-result>",
        "metadata": {"source": "shell"}});
    opencode_db::message(&c, "ses_c", 3, &other);
    let t = read_all(&db, "ses_c");
    let items = t.chat.items();
    assert_eq!(kinds(&t), ["brief", "news"]);
    assert_eq!(
        items[0].kind,
        Kind::Brief {
            text: "You are the bullpen coordinator for /r.\nNews follows.".into(),
            file: None
        }
    );
    assert_eq!(
        items[1].kind,
        Kind::News {
            text: "news: BP-7 is ready for review.\n  It <passed> its checks.".into(),
            task: Some("BP-7".into())
        }
    );
}

#[test]
fn a_session_is_found_by_its_recorded_id_alone() {
    let env = Env::new();
    let db = env.dir.join("opencode.db");
    assert_eq!(find(&db, MAIN), Err(Unfound::Nothing));
    opencode_db::load(&db, MAIN);
    assert_eq!(find(&db, MAIN), Ok((db.join(MAIN), Source::Recorded)));
    assert_eq!(find(&db, "ses_da3587b82ffeUnknownSession"), Err(Unfound::Nothing));
    assert_eq!(find(&db, ""), Err(Unfound::Nothing));
    assert_eq!(find(&db, "../etc"), Err(Unfound::Nothing));
    assert_eq!(session_of(&db.join(MAIN)), Some((db.as_path(), MAIN)));
    assert_eq!(session_of(Path::new("/p/-w/1b5e8c2a.jsonl")), None);
}

#[test]
fn a_turn_began_at_its_first_message_after_the_last_idle() {
    let env = Env::new();
    let db = env.dir.join("opencode.db");
    let e = opencode_db::load_upto(&db, MAIN, 4);
    let path = db.join(MAIN);
    assert_eq!(turn_began(&path), None);
    let c = opencode_db::connect(&db);
    opencode_db::message(&c, MAIN, 50, &e["messages"][4]);
    opencode_db::message(&c, MAIN, 60, &e["messages"][5]);
    assert_eq!(turn_began(&path), Some(stamp(1796850840126)));
    assert_eq!(stamp(1796850840126), "2026-12-09T21:14:00.126Z");
}

#[test]
fn a_steps_calls_after_a_running_one_are_read_and_its_words_once() {
    let env = Env::new();
    let db = env.dir.join("opencode.db");
    let e = opencode_db::load_upto(&db, MAIN, 28);
    let c = opencode_db::connect(&db);
    let mut step = e["messages"][28].clone();
    step["time"].as_object_mut().unwrap().remove("completed");
    let parts = step["content"].as_array().unwrap().clone();
    step["content"] = json!([]);
    opencode_db::message(&c, MAIN, 290, &step);
    let id = step["id"].as_str().unwrap();
    let mut running = parts[1].clone();
    running["state"]["status"] = json!("running");
    opencode_db::part(&c, MAIN, id, 0, &parts[0], 0);
    opencode_db::part(&c, MAIN, id, 1, &running, 0);
    opencode_db::part(&c, MAIN, id, 2, &parts[2], 0);
    let words = json!({"type": "text", "text": "Both started."});
    opencode_db::part(&c, MAIN, id, 3, &words, 0);
    opencode_db::part(&c, MAIN, id, 4, &parts[0], 0);
    let mut t = read_all(&db, MAIN);
    let states = |t: &Transcript| match &t.chat.items()[t.chat.items().len() - 2].kind {
        Kind::Tools { calls, .. } => calls.iter().map(|c| c.state).collect::<Vec<_>>(),
        k => panic!("{k:?}"),
    };
    assert_eq!(states(&t), [State::Running, State::Done]);
    let said = kinds(&t).iter().filter(|k| *k == "said").count();
    assert_eq!(kinds(&t).last().unwrap(), "said");
    assert_eq!(t.read().unwrap(), vec![], "read again, nothing changed");
    opencode_db::part(&c, MAIN, id, 1, &parts[1], 0);
    assert_eq!(t.read().unwrap().len(), 1);
    assert_eq!(states(&t), [State::Done, State::Done]);
    assert_eq!(kinds(&t).iter().filter(|k| *k == "said").count(), said);
}

#[test]
fn each_line_read_says_where_the_next_read_would_start_and_an_idles_is_the_next_message() {
    let env = Env::new();
    let db = env.dir.join("opencode.db");
    opencode_db::load_upto(&db, MAIN, 4);
    let path = session_path(&db, MAIN);
    let (lines, end) = read_lines(&path, 0).unwrap();
    let rows: Vec<String> = lines.iter().map(|(l, _)| l.clone()).collect();
    assert_eq!((rows, end), read_from(&path, 0).unwrap());
    let ends: Vec<u64> = lines.iter().map(|(_, at)| *at).collect();
    assert!(ends.windows(2).all(|w| w[0] <= w[1]), "{ends:?}");
    let (idle, at) = lines.last().unwrap();
    assert!(idle.contains("\"row\":\"idle\""), "{idle}");
    assert_eq!((*at, end), (41 << 32, 41 << 32), "past seq 40, the idle");
    let e = opencode_db::load_upto(&db, MAIN, 6);
    let c = opencode_db::connect(&db);
    let mut step = e["messages"][5].clone();
    step["time"].as_object_mut().unwrap().remove("completed");
    opencode_db::message(&c, MAIN, 60, &step);
    let (lines, end) = read_lines(&path, 41 << 32).unwrap();
    assert!(
        lines.iter().all(|(_, at)| (41 << 32..=end).contains(at)),
        "{lines:?} {end}"
    );
    assert_eq!(end >> 32, 60, "within the step still going");
}

#[test]
fn the_plugins_go_on_for_a_coordinator_with_no_wait_isnt_in_its_chat() {
    let env = Env::new();
    let db = env.dir.join("opencode.db");
    let c = opencode_db::connect(&db);
    let info = json!({"id": "ses_c", "location": {"directory": "/r"}, "time": {"created": 1, "updated": 1}});
    opencode_db::session(&c, &info);
    let typed = |seq: i64, text: &str| {
        let m = json!({"id": format!("m{seq}"), "type": "user", "time": {"created": seq}, "text": text});
        opencode_db::message(&c, "ses_c", seq, &m);
    };
    typed(1, "bullpen · news: BP-1 is ready for review.");
    typed(
        2,
        &format!("{NO_WAIT} Run `bullpen news --wait` with your shell tool's `background` set."),
    );
    typed(3, "Coordinator: and BP-2?");
    assert_eq!(kinds(&read_all(&db, "ses_c")), ["news", "coordinator"]);
}

#[test]
fn a_message_steered_in_is_typed_once_its_step_takes_it() {
    let env = Env::new();
    let db = env.dir.join("opencode.db");
    let e = opencode_db::load_upto(&db, MAIN, 17);
    let path = db.join(MAIN);
    let steer = "Also, at the end,  say the word BANANA.\n";
    assert!(!typed_since(&path, steer, None));
    assert!(typed_since(
        &path,
        "Use the shell tool to run: sleep 25 && echo slept. Then reply with the word finished.",
        None
    ));
    let c = opencode_db::connect(&db);
    opencode_db::message(&c, MAIN, 180, &e["messages"][17]);
    assert!(typed_since(&path, steer, None));
    assert!(typed_since(&path, steer, Some(1796850947307)));
    assert!(!typed_since(&path, steer, Some(1796850947308)));
    assert!(!typed_since(&path, "say the word BANANA", None));
    opencode_db::message(&c, MAIN, 190, &e["messages"][18]);
    opencode_db::message(&c, MAIN, 200, &e["messages"][19]);
    assert!(!typed_since(&path, steer, None), "its turn has ended since");
    assert!(!typed_since(&db.join("ses_da3587b82ffeUnknownSession"), steer, Some(0)));
}

#[test]
fn a_turn_that_failed_last_is_read_with_its_error_time_and_model() {
    let env = Env::new();
    let db = env.dir.join("opencode.db");
    opencode_db::load(&db, "limit-free-tier");
    let path = db.join("ses_bp387pickedid000000000001");
    let f = failed(&path).unwrap();
    assert_eq!(f.at, 1796851112002);
    assert_eq!(f.model.as_deref(), Some("opencode/deepseek-v4.1-flash-free"));
    assert_eq!(f.error["type"], "provider.free-limit");
    assert_eq!(f.error["retryAfterMs"], 9689000);
    let c = opencode_db::connect(&db);
    let again = json!({"id": "m9", "type": "user", "time": {"created": 1796851200000_i64}, "text": "go on"});
    opencode_db::message(&c, "ses_bp387pickedid000000000001", 100, &again);
    assert!(failed(&path).is_none(), "a message after it: it was continued");
    opencode_db::load(&db, MAIN);
    assert!(failed(&db.join(MAIN)).is_none());
}
