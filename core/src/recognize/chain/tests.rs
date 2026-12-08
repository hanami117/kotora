//! Franchise chains with made-up titles and ids: no test calls AniList.

use super::*;

const NOW: i64 = 1_800_000_000;

fn edges(v: &[(u32, &str)]) -> Vec<Edge> {
    v.iter().map(|(id, f)| Edge { id: *id, format: (*f).into() }).collect()
}

/// An entry: AniList id, MyAnimeList id (`al - 500`), format, count, prequels, sequels.
fn link(id: u32, title: &str, format: &str, episodes: Option<u32>, pre: &[(u32, &str)], seq: &[(u32, &str)]) -> Link {
    Link { anilist: id, mal: Some(id - 500), title: title.into(), format: format.into(), episodes, releasing: false, next_episode: None, prequels: edges(pre), sequels: edges(seq), at: NOW }
}

fn chains(links: Vec<Link>) -> Chains {
    let mut c = Chains::default();
    for l in links {
        c.insert(l);
    }
    c
}

/// Part 1 (13) and Part 2 (11), as in issue #7.
fn two_cours() -> Chains {
    chains(vec![
        link(1001, "Lanterns of Kirigaoka", "TV", Some(13), &[], &[(1002, "TV")]),
        link(1002, "Lanterns of Kirigaoka Part 2", "TV", Some(11), &[(1001, "TV")], &[]),
    ])
}

/// Three seasons: 13, 12 and 12.
fn three_seasons() -> Chains {
    chains(vec![
        link(2001, "Harbor Lights", "TV", Some(13), &[], &[(2002, "TV")]),
        link(2002, "Harbor Lights 2nd Season", "TV", Some(12), &[(2001, "TV")], &[(2003, "TV")]),
        link(2003, "Harbor Lights 3rd Season", "TV", Some(12), &[(2002, "TV")], &[]),
    ])
}

fn at(c: &Chains, id: u32, ep: u32) -> Option<(u32, u32, bool)> {
    c.absolute(id, ep, true, false).map(|a| (a.to, a.episode, a.sure))
}

#[test]
fn episode_22_of_part_2_is_its_episode_9() {
    let c = two_cours();
    let a = c.absolute(1002, 22, true, false).unwrap();
    assert_eq!((a.to, a.episode, a.overall, a.sure, a.from_match), (1002, 9, 22, true, false));
    assert_eq!(a.to_title, "Lanterns of Kirigaoka Part 2");
    // The same by MyAnimeList ids.
    let m = c.absolute(502, 22, false, false).unwrap();
    assert_eq!((m.to, m.episode, m.sure), (502, 9, true));
}

#[test]
fn part_1_past_its_count_moves_on_to_part_2() {
    let c = two_cours();
    assert_eq!(at(&c, 1001, 22), Some((1002, 9, true)));
    assert_eq!(at(&c, 1001, 14), Some((1002, 1, true)));
    assert_eq!(at(&c, 1001, 24), Some((1002, 11, true)));
    // Past the whole chain: nothing to say.
    assert_eq!(at(&c, 1001, 25), None);
    assert_eq!(c.absolute(501, 22, false, false).map(|a| (a.to, a.episode)), Some((502, 9)));
}

#[test]
fn an_episode_within_the_count_stays() {
    let c = two_cours();
    assert_eq!(at(&c, 1002, 9), None);
    assert_eq!(at(&c, 1002, 11), None);
    assert_eq!(at(&c, 1001, 13), None);
    assert_eq!(at(&c, 1001, 1), None);
}

#[test]
fn three_seasons_add_up() {
    let c = three_seasons();
    assert_eq!(at(&c, 2001, 30), Some((2003, 5, true)));
    assert_eq!(at(&c, 2002, 26), Some((2003, 1, true)));
    assert_eq!(at(&c, 2002, 25), Some((2002, 12, true)));
    assert_eq!(at(&c, 2003, 37), Some((2003, 12, true)));
    assert_eq!(at(&c, 2001, 38), None);
}

#[test]
fn a_file_naming_a_season_numbers_on_from_that_season() {
    // Season 1 is long (24): "S2 - 15" is season 3, episode 3, not season 1's 15th.
    let c = chains(vec![
        link(3001, "Clockwork Tanuki", "TV", Some(24), &[], &[(3002, "TV")]),
        link(3002, "Clockwork Tanuki 2nd Season", "TV", Some(12), &[(3001, "TV")], &[(3003, "TV")]),
        link(3003, "Clockwork Tanuki 3rd Season", "TV", Some(12), &[(3002, "TV")], &[]),
    ]);
    let a = c.absolute(3002, 15, true, true).unwrap();
    assert_eq!((a.to, a.episode, a.from_match), (3003, 3, true));
    // Without a season in the name, counting from season 1 would land before the match: it
    // counts on from the match instead.
    let b = c.absolute(3002, 15, true, false).unwrap();
    assert_eq!((b.to, b.episode, b.from_match), (3003, 3, true));
    // From season 1 when it lands at or after the match.
    assert_eq!(at(&c, 3002, 40), Some((3003, 4, true)));
}

#[test]
fn movies_and_specials_between_seasons_are_not_counted() {
    let c = chains(vec![
        link(4001, "Paper Crane Detective", "TV", Some(12), &[], &[(4010, "SPECIAL"), (4002, "MOVIE")]),
        link(4010, "Paper Crane Detective: Recap", "SPECIAL", Some(1), &[(4001, "TV")], &[]),
        link(4002, "Paper Crane Detective the Movie", "MOVIE", Some(1), &[(4001, "TV")], &[(4003, "TV")]),
        link(4003, "Paper Crane Detective 2nd Season", "TV", Some(12), &[(4002, "MOVIE")], &[(4011, "OVA"), (4004, "TV")]),
        link(4011, "Paper Crane Detective OVA", "OVA", Some(2), &[(4003, "TV")], &[]),
        link(4004, "Paper Crane Detective 3rd Season", "TV", Some(10), &[(4003, "TV")], &[]),
    ]);
    // 12 + 12 + 10: the movie and the OVA count for nothing.
    assert_eq!(at(&c, 4003, 20), Some((4003, 8, true)));
    assert_eq!(at(&c, 4001, 25), Some((4004, 1, true)));
    assert_eq!(at(&c, 4004, 34), Some((4004, 10, true)));
    // A movie matched is no season to count from.
    assert_eq!(at(&c, 4002, 5), None);
}

#[test]
fn an_airing_entry_uses_its_next_episode() {
    let mut c = two_cours();
    let mut p2 = link(1002, "Lanterns of Kirigaoka Part 2", "TV", None, &[(1001, "TV")], &[]);
    p2.releasing = true;
    p2.next_episode = Some(10);
    c.insert(p2);
    // Up to the next episode a file may exist: sure.
    assert_eq!(at(&c, 1002, 22), Some((1002, 9, true)));
    assert_eq!(at(&c, 1002, 23), Some((1002, 10, true)));
    // Within the aired ones: no move.
    assert_eq!(at(&c, 1002, 7), None);
    // Further than it aired: placed, but unsure.
    assert_eq!(at(&c, 1002, 24), Some((1002, 11, false)));
    assert_eq!(at(&c, 1001, 22), Some((1002, 9, true)));
}

#[test]
fn an_unknown_count_leaves_it_unsure_or_stops() {
    // Part 2 not aired yet, no count: placed but unsure.
    let mut c = two_cours();
    c.insert(link(1002, "Lanterns of Kirigaoka Part 2", "TV", None, &[(1001, "TV")], &[]));
    let a = c.absolute(1001, 22, true, false).unwrap();
    assert_eq!((a.to, a.episode, a.sure, a.count_unknown), (1002, 9, false, true));
    // An unknown count before the match: can't count from season 1, and nothing after it.
    let c = chains(vec![
        link(1001, "Lanterns of Kirigaoka", "TV", None, &[], &[(1002, "TV")]),
        link(1002, "Lanterns of Kirigaoka Part 2", "TV", Some(11), &[(1001, "TV")], &[]),
    ]);
    assert_eq!(at(&c, 1002, 22), None);
    // The matched entry's own count unknown (and not airing): nothing.
    let c = chains(vec![link(1001, "Lanterns of Kirigaoka", "TV", None, &[], &[])]);
    assert_eq!(at(&c, 1001, 22), None);
}

#[test]
fn a_link_not_kept_yet_is_wanted_and_says_nothing() {
    let c = chains(vec![link(1002, "Lanterns of Kirigaoka Part 2", "TV", Some(11), &[(1001, "TV")], &[])]);
    assert_eq!(at(&c, 1002, 22), None);
    assert_eq!(c.wanted(1002, true, NOW, &[]), Some(Query::AniList(1001)));
    assert_eq!(c.wanted(502, false, NOW, &[]), Some(Query::AniList(1001)));
    assert_eq!(c.wanted(1002, true, NOW, &[Query::AniList(1001)]), None, "asked already");
    assert_eq!(two_cours().wanted(1002, true, NOW, &[]), None);
    // Not kept at all: the entry itself, by the service's id.
    assert_eq!(Chains::default().wanted(502, false, NOW, &[]), Some(Query::Mal(502)));
    // An old entry is asked again.
    assert_eq!(two_cours().wanted(1002, true, NOW + FRESH_DONE, &[]), Some(Query::AniList(1002)));
}

#[test]
fn a_myanimelist_user_needs_the_destinations_myanimelist_id() {
    let mut c = two_cours();
    let mut p2 = link(1002, "Lanterns of Kirigaoka Part 2", "TV", Some(11), &[(1001, "TV")], &[]);
    p2.mal = None;
    c.insert(p2);
    assert_eq!(c.absolute(501, 22, false, false), None);
    assert!(c.absolute(1001, 22, true, false).is_some());
}

/// A fetch that answers from a set of entries and records what it was asked.
fn fake(all: Chains) -> (impl FnMut(Query) -> Fetched, std::rc::Rc<std::cell::RefCell<Vec<Query>>>) {
    let asked = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let a = asked.clone();
    let f = move |q: Query| {
        a.borrow_mut().push(q);
        Ok(match q {
            Query::AniList(id) => all.links.get(&id).cloned(),
            Query::Mal(id) => all.links.values().find(|l| l.mal == Some(id)).cloned(),
        })
    };
    (f, asked)
}

#[test]
fn ensure_fetches_the_chain_once_and_keeps_it() {
    let st = Store::open_memory().unwrap();
    let mut c = Chains::default();
    let (mut f, asked) = fake(three_seasons());
    // A MyAnimeList user matched season 2.
    assert!(ensure(&st, &mut c, 1502, false, NOW, &mut f));
    assert_eq!(*asked.borrow(), vec![Query::Mal(1502), Query::AniList(2001), Query::AniList(2003)]);
    assert_eq!(c.absolute(1502, 26, false, false).map(|a| (a.to, a.episode)), Some((1503, 1)));
    // Kept: the next look asks nothing, also after a restart.
    let mut again = Chains::load(&st);
    assert_eq!(again, c);
    assert!(!ensure(&st, &mut again, 1502, false, NOW + 60, &mut f));
    assert_eq!(asked.borrow().len(), 3);
    // Forgotten after a long time unused.
    let mut late = Chains::load(&st);
    let (mut f2, asked2) = fake(three_seasons());
    assert!(ensure(&st, &mut late, 1502, false, NOW + KEEP + 1, &mut f2));
    assert_eq!(asked2.borrow().len(), 3);
}

#[test]
fn ensure_holds_off_after_a_429_or_a_failure() {
    let st = Store::open_memory().unwrap();
    let mut c = Chains::default();
    let mut n = 0;
    let mut wait = |_q: Query| -> Fetched {
        n += 1;
        Err(AirFail::Wait(120))
    };
    assert!(ensure(&st, &mut c, 1002, true, NOW, &mut wait));
    assert!(!ensure(&st, &mut c, 1002, true, NOW + 60, &mut wait), "held");
    assert_eq!(n, 1);
    let mut failed = |_q: Query| -> Fetched { Err(AirFail::Failed) };
    ensure(&st, &mut c, 1002, true, NOW + 121, &mut failed);
    assert_eq!(c.hold_until, NOW + 121 + FAIL_HOLD);
    // No such anime: asked once, nothing kept.
    let mut none = |_q: Query| -> Fetched { Ok(None) };
    let mut fresh = Chains::default();
    assert!(!ensure(&st, &mut fresh, 77, true, NOW, &mut none));
    assert!(fresh.is_empty());
}

#[test]
fn a_cycle_in_the_relations_ends_the_walk() {
    let c = chains(vec![
        link(5001, "Mikan-iro no Sora", "TV", Some(12), &[(5002, "TV")], &[(5002, "TV")]),
        link(5002, "Mikan-iro no Sora 2", "TV", Some(12), &[(5001, "TV")], &[(5001, "TV")]),
    ]);
    // Never loops.
    let _ = at(&c, 5001, 30);
    assert_eq!(c.wanted(5001, true, NOW, &[]), None);
}
