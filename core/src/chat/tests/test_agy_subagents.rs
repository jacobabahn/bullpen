use super::super::subagents::{Followed, Subagent, STALE};
use super::*;
use crate::testenv::Env;
use std::time::{Duration, SystemTime};

const QUICK: &str = "f85b10f4-18c6-427c-9154-794eac11f345";
const SLOW: &str = "c43277cb-410d-4047-a7a9-3c86e2c2016a";
const LISTER: &str = "9fb2dd22-4598-4101-a058-7bbc28c26fb4";

fn fixture(version: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("src/chat/tests/fixtures/agy-{version}"))
}

fn lines(path: &Path) -> Vec<String> {
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(String::from)
        .collect()
}

fn step(line: &str) -> u64 {
    serde_json::from_str::<Value>(line).unwrap()["step_index"]
        .as_u64()
        .unwrap()
}

struct Brain {
    env: Env,
    from: PathBuf,
}

impl Brain {
    fn new(version: &str) -> Brain {
        Brain {
            env: Env::new(),
            from: fixture(version),
        }
    }

    fn log(&self, conversation: &str) -> PathBuf {
        agy::transcript(&self.from.join(conversation)).unwrap()
    }

    fn path(&self, conversation: &str) -> PathBuf {
        let log = self.log(conversation);
        let rel = log.strip_prefix(&self.from).unwrap();
        self.env.dir.join("brain").join(rel)
    }

    fn upto(&self, conversation: &str, last: u64) -> PathBuf {
        let path = self.path(conversation);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let kept: Vec<String> = lines(&self.log(conversation))
            .into_iter()
            .filter(|l| step(l) <= last)
            .collect();
        std::fs::write(&path, kept.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
        let written = serde_json::from_str::<Value>(kept.last().unwrap()).unwrap();
        let file = std::fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(at(str_at(&written, "created_at"))).unwrap();
        path
    }

    fn whole(&self, conversation: &str) {
        self.upto(conversation, u64::MAX);
    }

    fn state(&self, parent: &str, agent: &str, state: &str) {
        let dir = self.path(parent).parent().unwrap().parent().unwrap().join("subagents");
        std::fs::create_dir_all(&dir).unwrap();
        let v = serde_json::json!({"conversationId": agent, "state": state});
        std::fs::write(dir.join(format!("{agent}.json")), v.to_string()).unwrap();
    }
}

fn at(stamp: &str) -> SystemTime {
    SystemTime::from(crate::timeutil::parse(stamp).unwrap())
}

fn soon() -> SystemTime {
    at("2026-12-09T08:31:40Z")
}

fn roles(agents: &[Subagent]) -> Vec<&str> {
    agents.iter().map(|a| a.role.as_str()).collect()
}

#[test]
fn three_called_at_once_run_with_their_roles_and_each_ends_with_its_report() {
    let parent = "d6288549-7b66-4bed-84f7-00eeb5d21461";
    let brain = Brain::new("1.5.27");
    let path = brain.upto(parent, 1);
    let mut f = Followed::new(path);
    let called = f.read(soon());
    assert_eq!(roles(&called), ["Quick Sleeper", "Slow Sleeper", "File Lister"]);
    let first = &called[0];
    assert_eq!(
        (
            first.id.as_str(),
            first.kind.as_str(),
            first.at.as_str(),
            first.doing.as_str()
        ),
        ("step-1-0", "self", "2026-12-09T08:27:17Z", "")
    );
    brain.upto(QUICK, 1);
    brain.upto(SLOW, 1);
    brain.upto(LISTER, 3);
    brain.upto(parent, 5);
    let doing: Vec<String> = f.read(soon()).into_iter().map(|a| a.doing).collect();
    assert_eq!(
        doing,
        [
            "Sleep 15 seconds and echo quick",
            "Run sleep and echo command",
            "Sleep for 40 seconds"
        ]
    );
    brain.upto(parent, 6);
    assert_eq!(roles(&f.read(soon())), ["Slow Sleeper", "File Lister"]);
    brain.upto(parent, 8);
    assert_eq!(roles(&f.read(soon())), ["Slow Sleeper"]);
    brain.upto(parent, 11);
    assert_eq!(f.read(soon()), vec![]);
}

#[test]
fn a_killed_one_ends_and_one_that_asks_its_agent_waits_until_it_is_answered() {
    let parent = "b81163e9-f395-4556-848f-515043ac8e9f";
    let (long, asker) = (
        "e0ae2777-6639-4af8-ba3f-feea7fb15737",
        "cc42c0fa-b21c-4be4-ac2c-d368660882a4",
    );
    let brain = Brain::new("1.5.27");
    brain.whole(long);
    brain.whole(asker);
    let mut f = Followed::new(brain.upto(parent, 8));
    let running = f.read(soon());
    assert_eq!(roles(&running), ["Long Sleeper"]);
    assert_eq!(running[0].doing, "Sleep for 600 seconds");
    brain.upto(parent, 9);
    assert_eq!(f.read(soon()), vec![]);
    brain.upto(parent, 14);
    assert_eq!(roles(&f.read(soon())), ["Asker"]);
    brain.upto(parent, 17);
    assert_eq!(f.read(soon()), vec![], "its question to its agent");
    brain.upto(parent, 18);
    assert_eq!(roles(&f.read(soon())), ["Asker"], "answered");
    brain.upto(parent, 22);
    assert_eq!(f.read(soon()), vec![]);
}

#[test]
fn one_antigravity_says_was_killed_ends_though_its_agent_never_said_so() {
    let parent = "d6288549-7b66-4bed-84f7-00eeb5d21461";
    let brain = Brain::new("1.5.27");
    let mut f = Followed::new(brain.upto(parent, 5));
    brain.state(parent, SLOW, "SUBAGENT_STATE_ALIVE");
    assert_eq!(f.read(soon()).len(), 3);
    brain.state(parent, SLOW, "SUBAGENT_STATE_KILLED");
    assert_eq!(roles(&f.read(soon())), ["Quick Sleeper", "File Lister"]);
}

#[test]
fn the_older_format_of_1_5_13_reads_the_same() {
    let parent = "451af342-6fb8-497f-af99-b389b43b6a7c";
    let brain = Brain::new("1.5.13");
    brain.whole("bb581199-ffb7-4a76-8432-6ccdb4892294");
    brain.whole("7412c465-842b-4370-a3bc-7d519598efbf");
    let mut f = Followed::new(brain.upto(parent, 159));
    let soon = || at("2026-11-20T18:27:10Z");
    let running = f.read(soon());
    assert_eq!(roles(&running), ["Codebase Interop Auditor", "Antigravity CLI Prober"]);
    let kinds: Vec<&str> = running.iter().map(|a| a.kind.as_str()).collect();
    assert_eq!(kinds, ["research", "self"]);
    assert!(running.iter().all(|a| !a.doing.is_empty()), "{running:?}");
    brain.upto(parent, 161);
    assert_eq!(roles(&f.read(soon())), ["Antigravity CLI Prober"]);
    brain.upto(parent, 163);
    assert_eq!(f.read(soon()), vec![]);
}

#[test]
fn a_restart_of_antigravity_stops_them_all() {
    let parent = "d6288549-7b66-4bed-84f7-00eeb5d21461";
    let brain = Brain::new("1.5.27");
    let path = brain.upto(parent, 5);
    let mut f = Followed::new(path.clone());
    assert_eq!(f.read(soon()).len(), 3);
    let notice = "The following is a <SYSTEM_MESSAGE> not actually sent by the user.\n\n<SYSTEM_MESSAGE>\n[Message] timestamp=2026-12-09T08:28:00Z sender=system priority=MESSAGE_PRIORITY_LOW content=[Notice] All your subagents and background tasks have been stopped due to server restart. If you want a subagent to continue working, it needs to be revived by sending it a new message.\n</SYSTEM_MESSAGE>";
    let line = serde_json::json!({"step_index": 6, "source": "SYSTEM", "type": "SYSTEM_MESSAGE", "status": "DONE",
        "created_at": "2026-12-09T08:28:00Z", "content": notice});
    let mut text = std::fs::read_to_string(&path).unwrap();
    text.push_str(&format!("{line}\n"));
    std::fs::write(&path, text).unwrap();
    assert_eq!(f.read(soon()), vec![]);
}

#[test]
fn a_follower_kept_between_calls_and_results_still_finds_their_conversations() {
    let parent = "d6288549-7b66-4bed-84f7-00eeb5d21461";
    let brain = Brain::new("1.5.27");
    brain.upto(QUICK, 1);
    let mut f = Followed::new(brain.upto(parent, 1));
    assert_eq!(f.count(soon()), 3);
    let mut again = Followed::resumed(&f.kept()).unwrap();
    brain.upto(parent, 4);
    let running = again.read(soon());
    assert_eq!(running[0].doing, "Sleep 15 seconds and echo quick");
    brain.upto(parent, 6);
    assert_eq!(roles(&again.read(soon())), ["Slow Sleeper", "File Lister"]);
}

#[test]
fn a_follower_kept_while_one_waits_on_its_agent_counts_it_again_once_answered() {
    let parent = "b81163e9-f395-4556-848f-515043ac8e9f";
    let brain = Brain::new("1.5.27");
    brain.whole("cc42c0fa-b21c-4be4-ac2c-d368660882a4");
    let mut f = Followed::new(brain.upto(parent, 17));
    assert_eq!(f.read(soon()), vec![]);
    let mut again = Followed::resumed(&f.kept()).unwrap();
    brain.upto(parent, 18);
    assert_eq!(roles(&again.read(soon())), ["Asker"]);
    let mut once_more = Followed::resumed(&again.kept()).unwrap();
    brain.upto(parent, 22);
    assert_eq!(once_more.read(soon()), vec![]);
}

#[test]
fn one_whose_conversation_went_quiet_is_taken_as_gone() {
    let parent = "d6288549-7b66-4bed-84f7-00eeb5d21461";
    let brain = Brain::new("1.5.27");
    for c in [QUICK, SLOW, LISTER] {
        brain.upto(c, 1);
    }
    let mut f = Followed::new(brain.upto(parent, 5));
    let later = at("2026-12-09T08:27:28Z") + STALE + Duration::from_secs(60);
    assert_eq!(f.read(later), vec![]);
}

#[test]
fn a_result_that_failed_ends_its_call_and_other_tools_start_none() {
    let mut l = Launches::default();
    let plan = serde_json::json!({"step_index": 1, "type": "PLANNER_RESPONSE", "created_at": "2026-12-09T08:00:00Z",
        "tool_calls": [{"name": "run_command", "args": {"CommandLine": "ls"}},
                       {"name": "invoke_subagent", "args": {"Prompt": "go", "TypeName": "research"}}]});
    l.line(&plan.to_string());
    let roles: Vec<&str> = l.running().map(|l| l.role.as_str()).collect();
    assert_eq!(roles, ["research"]);
    for (i, (status, content)) in [("DONE", "Command exited with code 0."), ("ERROR", "no such agent")]
        .into_iter()
        .enumerate()
    {
        let result = serde_json::json!({"step_index": 2 + i, "type": "GENERIC", "status": status,
            "created_at": "2026-12-09T08:00:01Z", "content": content});
        l.line(&result.to_string());
    }
    assert_eq!(l.running().count(), 0);
}

#[test]
fn a_message_names_its_sender_and_a_result_its_conversation() {
    let told = "<SYSTEM_MESSAGE>\n[Message] timestamp=2026-12-09T08:27:51Z sender=f85b10f4 priority=MESSAGE_PRIORITY_HIGH content=done sender=x\n</SYSTEM_MESSAGE>";
    assert_eq!(sender(told), Some("f85b10f4"));
    assert_eq!(sender("no header"), None);
    let made = "Created the following subagent:\n{\n  \"conversationId\":  \"9fb2\",\n  \"workspaceUris\": []\n}\nThe subagent will send you a message when it has completed its task.";
    assert_eq!(created(made).as_deref(), Some("9fb2"));
    assert_eq!(created("Message sent to \"9fb2\"."), None);
}
