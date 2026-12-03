use super::*;

#[test]
fn panels_are_named_in_a_list_once_each_and_anything_else_is_refused() {
    assert_eq!(panels("health, limit,health").unwrap(), [Panel::Health, Panel::Limit]);
    assert_eq!(panels("").unwrap(), []);
    assert!(panels("limit,weather").unwrap_err().contains("no panel weather"));
}

#[test]
fn an_answer_has_the_panels_asked_for_in_their_order() {
    let mut p = Panels::default();
    p.json[Panel::Limit.at()] = Some(Arc::from(r#"{"limited":false}"#));
    p.json[Panel::Health.at()] = Some(Arc::from(r#"{"lines":[]}"#));
    assert!(p.has(&[Panel::Health, Panel::Limit]));
    assert!(!p.has(&[Panel::Limit, Panel::Stats]));
    let answer: Value = serde_json::from_str(&p.answer(&[Panel::Health, Panel::Limit])).unwrap();
    assert_eq!(
        answer.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["health", "limit"]
    );
    assert_eq!(answer["limit"]["limited"], false);
}

#[test]
fn a_panel_no_one_wants_is_worked_out_no_more_and_its_stats_are_forgotten() {
    let inputs = Inputs {
        state: std::env::temp_dir().join("bullpen-web-mission-none"),
        bullpen: "/nonexistent/bullpen".into(),
    };
    let doctor = doctor::Doctor::new(inputs.clone());
    let snapshot = crate::fleet::Snapshot {
        n: 1,
        json: r#"{"repos": []}"#.into(),
    };
    let mut kept = Kept::default();
    let all = kept.work([true, true, true, false], &snapshot, &inputs, &doctor);
    assert!(all[..3].iter().all(Option::is_some));
    assert!(all[3].is_none());
    let none = kept.work([false; 4], &snapshot, &inputs, &doctor);
    assert!(none.iter().all(Option::is_none));
    assert!(doctor.last().started.is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_worker_does_nothing_while_no_panel_is_wanted() {
    let (snapshots, latest) = watch::channel(Arc::new(crate::fleet::Snapshot {
        n: 1,
        json: r#"{"repos": []}"#.into(),
    }));
    let inputs = Inputs {
        state: std::env::temp_dir().join("bullpen-web-mission-idle"),
        bullpen: "/nonexistent/bullpen".into(),
    };
    let mission = Mission::start(inputs, latest);
    let rounds = || mission.rounds.load(Ordering::Relaxed);
    for n in 2..5 {
        snapshots.send_replace(Arc::new(crate::fleet::Snapshot {
            n,
            json: r#"{"repos": []}"#.into(),
        }));
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(rounds(), 0);
    let mut w = mission.watch(&[Panel::Limit]);
    w.rx.wait_for(|p| p.has(&[Panel::Limit])).await.unwrap();
    assert!(rounds() > 0);
    drop(w);
    tokio::time::sleep(EVERY + Duration::from_millis(300)).await;
    let idle = rounds();
    assert!(mission.tx.borrow().json.iter().all(Option::is_none));
    snapshots.send_replace(Arc::new(crate::fleet::Snapshot {
        n: 9,
        json: r#"{"repos": []}"#.into(),
    }));
    tokio::time::sleep(EVERY + Duration::from_millis(300)).await;
    assert_eq!(rounds(), idle);
}
