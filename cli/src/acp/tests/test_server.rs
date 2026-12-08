use super::*;
use crate::acp::fake::{texts, turn, Client, World};

#[test]
fn initialize_answers_as_t3_expects() {
    let w = World::new("server-init");
    let mut t3 = Client::start(&w);
    let (_, init) = t3.call("initialize", json!({"protocolVersion": 2, "clientCapabilities": {}}));
    let r = &init["result"];
    assert_eq!(r["protocolVersion"], 1);
    assert_eq!(r["agentCapabilities"]["loadSession"], true);
    assert_eq!(
        r["agentCapabilities"]["sessionCapabilities"],
        json!({"list": {}, "resume": {}})
    );
    assert_eq!(r["authMethods"], json!([]));
    let (_, unknown) = t3.call("session/set_mode", json!({}));
    assert_eq!(unknown["error"]["code"], -32601);
    t3.close();
}

#[test]
fn a_stray_session_new_records_nothing() {
    let w = World::new("server-stray");
    let mut t3 = Client::start(&w);
    let a = t3.session();
    let b = t3.session();
    assert_ne!(a, b);
    t3.close();
    assert!(!map::path(&w.repo).exists(), "t3.json isn't written");
}

#[test]
fn a_bound_session_loads_and_resumes_with_no_replay_and_an_unknown_one_doesnt() {
    let w = World::new("server-load");
    w.write("BP-1", &turn(1, "go"));
    let mut t3 = Client::start(&w);
    let sid = t3.session();
    let id = t3.prompt(&sid, "[bullpen attach BP-1]");
    t3.answer(id);
    t3.close();
    let mut t3 = Client::start(&w);
    let _stray = t3.session();
    for method in ["session/load", "session/resume"] {
        let (updates, ok) = t3.call(method, json!({"sessionId": sid, "cwd": "/p", "mcpServers": []}));
        assert_eq!((updates, ok["result"].clone()), (vec![], json!({})), "{method}");
    }
    let (_, missing) = t3.call("session/load", json!({"sessionId": "nobody", "cwd": "/p"}));
    assert_eq!(missing["error"]["code"], -32002);
    let (_, list) = t3.call("session/list", json!({"cwd": "/p"}));
    let sessions = list["result"]["sessions"].as_array().unwrap();
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0]["sessionId"], json!(sid));
    assert_eq!(sessions[0]["title"], "BP-1 · Fix the login");
    t3.close();
}

#[test]
fn a_thread_in_a_folder_that_only_holds_the_repo_attaches_by_the_root_named_and_then_goes_by_its_session() {
    let w = World::new("server-outside");
    w.write("BP-1", &turn(1, "go"));
    let root = w.repo.root_str();
    let mut t3 = Client::start(&w);
    let sid = t3.session_in("/home/dev");
    let id = t3.prompt(&sid, &crate::acp::marker::attach("BP-1", &root));
    let (updates, _) = t3.answer(id);
    assert!(
        texts(&updates).iter().any(|t| t.contains("Turn 1 done.")),
        "{updates:?}"
    );
    assert_eq!(map::by_session(&w.repo, &sid).as_deref(), Some("BP-1"));
    let id = t3.prompt(&sid, "[bullpen catch-up BP-1: 1 turn]");
    let (updates, _) = t3.answer(id);
    assert!(
        !texts(&updates).iter().any(|t| t.contains("isn't a repository")),
        "{updates:?}"
    );
    t3.close();
    let mut t3 = Client::start(&w);
    let (_, ok) = t3.call(
        "session/load",
        json!({"sessionId": sid, "cwd": "/home/dev", "mcpServers": []}),
    );
    assert_eq!(ok["result"], json!({}));
    t3.close();
}

#[test]
fn an_unknown_session_in_a_folder_with_no_repo_says_so() {
    let w = World::new("server-nowhere");
    w.write("BP-1", &turn(1, "go"));
    let mut t3 = Client::start(&w);
    let sid = t3.session_in("/home/dev");
    for text in ["[bullpen attach BP-1]", "[bullpen BP-1] coordinator: go"] {
        let id = t3.prompt(&sid, text);
        let (updates, done) = t3.answer(id);
        assert_eq!(done["result"]["stopReason"], "end_turn");
        assert_eq!(
            texts(&updates),
            ["This thread's folder isn't a repository bullpen knows."],
            "{text}"
        );
    }
    let (_, missing) = t3.call("session/load", json!({"sessionId": sid, "cwd": "/home/dev"}));
    assert_eq!(missing["error"]["code"], -32002);
    t3.close();
    assert!(!map::path(&w.repo).exists(), "nothing is bound");
}

#[test]
fn a_bound_session_wins_over_a_folder_in_another_repo() {
    let w = World::new("server-nested");
    w.write("BP-1", &turn(1, "go"));
    let outer = Repo {
        root: PathBuf::from("/outer"),
        dir: w.repo.dir.parent().unwrap().join("outer-state"),
        cfg: Default::default(),
        own: Default::default(),
    };
    let (inner, known) = (w.repo.clone(), vec![outer.clone(), w.repo.clone()]);
    let in_either = move |f: &Path| match f.starts_with(&inner.root) {
        true => Some(inner.clone()),
        false => f.starts_with("/outer").then(|| outer.clone()),
    };
    let ctx = Ctx {
        repo_of: Box::new(in_either),
        repos: Box::new(move || known.clone()),
        ..w.ctx()
    };
    let mut t3 = Client::serving(ctx);
    let sid = t3.session_in("/outer");
    let id = t3.prompt(&sid, &crate::acp::marker::attach("BP-1", &w.repo.root_str()));
    t3.answer(id);
    let id = t3.prompt(&sid, "[bullpen catch-up BP-1: 1 turn]");
    let (updates, _) = t3.answer(id);
    assert_eq!(texts(&updates), ["_Nothing missed._"], "BP-1 is found in its own repo");
    t3.close();
}

#[test]
fn after_a_rebuild_the_next_message_goes_to_the_new_program_with_the_sessions_it_knew() {
    let w = World::new("server-rebuilt");
    w.write("BP-1", &turn(1, "go"));
    let mut t3 = Client::start(&w);
    let sid = t3.session();
    let id = t3.prompt(&sid, "[bullpen attach BP-1]");
    t3.answer(id);
    let (_, stray) = t3.call("session/new", json!({"cwd": "/home/dev", "mcpServers": []}));
    let stray = stray["result"]["sessionId"].as_str().unwrap().to_string();
    w.rebuild();
    w.write("BP-1", &turn(2, "more"));
    let id = t3.prompt(&sid, "[bullpen catch-up BP-1: 1 turn]");
    let carry = t3.carried();
    assert_eq!(carry.sessions.get(&sid), Some(&PathBuf::from("/p")));
    assert_eq!(carry.sessions.get(&stray), Some(&PathBuf::from("/home/dev")));
    let pending = String::from_utf8(carry.pending.clone()).unwrap();
    assert!(pending.contains("[bullpen catch-up BP-1: 1 turn]"), "{pending}");
    t3.reloaded(w.ctx(), carry);
    let (updates, done) = t3.answer(id);
    assert_eq!(done["result"]["stopReason"], "end_turn");
    assert!(
        texts(&updates).iter().any(|t| t.contains("Turn 2 done.")),
        "{updates:?}"
    );
    let id = t3.prompt(&stray, "[bullpen catch-up BP-1: 1 turn]");
    let (updates, _) = t3.answer(id);
    assert_eq!(
        texts(&updates),
        ["This thread's folder isn't a repository bullpen knows."],
        "the stray session's folder came along"
    );
    t3.close();
}

#[test]
fn a_rebuild_during_a_run_waits_for_the_run_to_end() {
    let w = World::new("server-rebuilt-mid-run");
    w.write("BP-1", &turn(1, "go"));
    let mut t3 = Client::start(&w);
    let sid = t3.session();
    let id = t3.prompt(&sid, "[bullpen attach BP-1]");
    t3.answer(id);
    w.write("BP-1", &crate::acp::fake::opening(2, "a long one"));
    let run = t3.prompt(&sid, "[bullpen BP-1] coordinator: a long one");
    let mut shown = vec![t3.next_update()];
    w.rebuild();
    let (during, new) = t3.call("session/new", json!({"cwd": "/p", "mcpServers": []}));
    assert!(
        new["result"]["sessionId"].is_string(),
        "answered while the run goes on: {new}"
    );
    w.write("BP-1", &[crate::acp::fake::stop("t2-stop")]);
    let (rest, done) = t3.answer(run);
    assert_eq!(done["result"]["stopReason"], "end_turn");
    shown.extend(during.into_iter().chain(rest));
    assert!(texts(&shown).iter().any(|t| t.contains("Turn 2 done.")), "{shown:?}");
    t3.prompt(&sid, "[bullpen catch-up BP-1: 0 turns]");
    let carry = t3.carried();
    assert!(String::from_utf8(carry.pending).unwrap().contains("catch-up"));
}
