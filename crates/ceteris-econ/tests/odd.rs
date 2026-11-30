//! `docs/odd.md` lists the tick's systems in the order they run (ODD element 3, #783): a system
//! added, removed or reordered in the schedule fails here until the description follows.

use ceteris_econ::systems::schedule;

#[test]
fn odd_process_list_matches_the_schedule() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/odd.md");
    let text = std::fs::read_to_string(path).expect(path);
    let section = text
        .split("\n## 3. Process overview and scheduling")
        .nth(1)
        .and_then(|s| s.split("\n## ").next())
        .expect("docs/odd.md has element 3");
    let listed: Vec<(String, u16)> = section
        .lines()
        .filter_map(|line| {
            let (number, rest) = line.split_once(". `")?;
            number.parse::<u32>().ok()?;
            let (name, rest) = rest.split_once("` (")?;
            let id = rest.split_once(')')?.0.parse().ok()?;
            Some((name.to_owned(), id))
        })
        .collect();
    let scheduled: Vec<(String, u16)> = schedule()
        .systems()
        .iter()
        .map(|s| (s.name.to_owned(), s.id.0))
        .collect();
    assert_eq!(listed, scheduled);
}
