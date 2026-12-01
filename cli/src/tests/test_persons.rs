use super::*;

#[test]
fn a_role_is_an_agents_unless_its_a_coordinators_or_a_boards() {
    assert_eq!(agent_of("BP-3").as_deref(), Some("BP-3's worker"));
    assert_eq!(agent_of("BP-3 review").as_deref(), Some("BP-3's reviewer"));
    for role in ["", "coordinator", "board"] {
        assert_eq!(agent_of(role), None);
    }
}
