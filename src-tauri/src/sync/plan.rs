//! Who changed what since the last sync, and what to do about it. No files
//! are touched here: three lists go in, a list of steps comes out.

use std::collections::{BTreeMap, BTreeSet};

use super::files::unit_of;
use super::{Listing, Manifest};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// Computer → phone, and the reverse.
    Pull,
    Push,
    /// The file was deleted on the other side.
    DeleteHere,
    DeleteThere,
    /// Review history: keep the lines of both.
    Join,
    /// `meta.json` changed on both sides: the newer one wins.
    Newest,
}

#[derive(Debug, Default, PartialEq)]
pub struct Plan {
    pub steps: Vec<(String, Act)>,
    /// Notebooks or files edited on both sides. The phone's version is kept
    /// under another name first; the steps then bring in the computer's.
    pub conflicts: Vec<String>,
    /// Already the same on both sides.
    pub same: Vec<String>,
}

impl Plan {
    /// More than half of one side would go: probably a mistake (an emptied
    /// folder, the wrong vault), so ask first.
    pub fn wipes_out(&self, here: usize, there: usize) -> bool {
        let count = |a| self.steps.iter().filter(|(_, x)| *x == a).count();
        let many = |n: usize, of: usize| n > 10 && n * 2 > of;
        many(count(Act::DeleteHere), here) || many(count(Act::DeleteThere), there)
    }
}

pub const REVIEWS: &str = ".tansu/reviews.jsonl";
const LOCKED: &str = ".tansu/locked/";

/// Parts of the vault that neither side may touch now: the plain files of
/// workspaces with a password, and the encrypted copy while one is unlocked
/// (it is out of date until it is locked again).
pub fn is_private(rel: &str, here: &Listing, there: &Listing) -> bool {
    if let Some(name) = rel
        .strip_prefix(LOCKED)
        .and_then(|n| n.strip_suffix(".tlock"))
    {
        return [here, there]
            .iter()
            .any(|s| s.open.iter().any(|o| o == name));
    }
    let ws = rel.split('/').next().unwrap_or_default();
    [here, there]
        .iter()
        .any(|s| s.protected.iter().any(|p| p == ws))
}

/// `base` is what both sides had after the last sync.
pub fn plan(base: &Manifest, here: &Listing, there: &Listing) -> Plan {
    let all: BTreeSet<&String> = [base, &here.files, &there.files]
        .into_iter()
        .flat_map(Manifest::keys)
        .collect();
    let mut units: BTreeMap<&str, Vec<&String>> = BTreeMap::new();
    for p in all {
        if !is_private(p, here, there) {
            units.entry(unit_of(p)).or_default().push(p);
        }
    }
    let mut out = Plan::default();
    for (unit, paths) in units {
        plan_unit(unit, &paths, base, &here.files, &there.files, &mut out);
    }
    out
}

fn plan_unit(
    unit: &str,
    paths: &[&String],
    base: &Manifest,
    here: &Manifest,
    there: &Manifest,
    out: &mut Plan,
) {
    let known = paths.iter().any(|p| base.contains_key(*p));
    let has = |side: &Manifest| paths.iter().any(|p| side.contains_key(*p));
    let edited = |side: &Manifest| {
        paths
            .iter()
            .any(|p| side.contains_key(*p) && side.get(*p) != base.get(*p))
    };
    // A notebook deleted on one side and edited on the other comes back
    // whole, not just the files that were edited.
    if known && !has(here) && edited(there) {
        let all = paths.iter().filter(|p| there.contains_key(**p));
        out.steps.extend(all.map(|p| (p.to_string(), Act::Pull)));
        return;
    }
    if known && !has(there) && edited(here) {
        let all = paths.iter().filter(|p| here.contains_key(**p));
        out.steps.extend(all.map(|p| (p.to_string(), Act::Push)));
        return;
    }

    let mut clash = false;
    let mut steps = Vec::new();
    for p in paths {
        let (b, h, t) = (base.get(*p), here.get(*p), there.get(*p));
        if h == t {
            out.same.push(p.to_string());
            continue;
        }
        let act = match (h, t) {
            // Engine files say which programs the computer runs, so they only
            // ever come from the computer.
            (_, Some(_)) if p.starts_with(".tansu/engines/") => Act::Pull,
            (Some(_), None) if p.starts_with(".tansu/engines/") => Act::DeleteHere,
            (_, Some(_)) if h == b => Act::Pull,
            (_, None) if h == b => Act::DeleteHere,
            (Some(_), _) if t == b => Act::Push,
            (None, _) if t == b => Act::DeleteThere,
            // Changed on both sides. An edit beats a deletion.
            (Some(_), None) => Act::Push,
            (None, _) => Act::Pull,
            (Some(_), Some(_)) => both_changed(unit, p, &mut clash),
        };
        steps.push((p.to_string(), act));
    }
    if clash {
        out.conflicts.push(unit.to_string());
        // The computer's version takes over the name, details included.
        for (_, act) in &mut steps {
            if *act == Act::Newest {
                *act = Act::Pull;
            }
        }
    }
    out.steps.extend(steps);
}

fn both_changed(unit: &str, path: &str, clash: &mut bool) -> Act {
    if path == REVIEWS {
        return Act::Join;
    }
    if let Some(inner) = path.strip_prefix(unit).filter(|r| !r.is_empty()) {
        if inner == "/meta.json" {
            return Act::Newest;
        }
        // Results are made on the computer and can be made again.
        if inner.starts_with("/outputs/") {
            return Act::Pull;
        }
    } else if path.starts_with(".tansu/") && !path.starts_with(LOCKED) {
        return Act::Pull; // settings and libraries: the computer is in charge
    }
    *clash = true;
    Act::Pull
}

#[cfg(test)]
mod tests {
    use super::*;

    fn side(files: &[(&str, &str)]) -> Listing {
        Listing {
            files: manifest(files),
            ..Listing::default()
        }
    }
    fn manifest(files: &[(&str, &str)]) -> Manifest {
        files
            .iter()
            .map(|(p, h)| (p.to_string(), h.to_string()))
            .collect()
    }
    /// The steps as one line each: `pull A.tansu/notebook.md`.
    fn steps(base: &[(&str, &str)], here: &[(&str, &str)], there: &[(&str, &str)]) -> Vec<String> {
        let p = plan(&manifest(base), &side(here), &side(there));
        let mut v: Vec<String> = p.steps.iter().map(|(p, a)| format!("{a:?} {p}")).collect();
        v.extend(p.conflicts.iter().map(|c| format!("Both {c}")));
        v
    }

    #[test]
    fn one_side_changed() {
        let b = [("a.md", "1")];
        assert!(steps(&b, &b, &b).is_empty());
        assert_eq!(steps(&b, &b, &[("a.md", "2")]), ["Pull a.md"]);
        assert_eq!(steps(&b, &[("a.md", "2")], &b), ["Push a.md"]);
        assert_eq!(steps(&b, &b, &[]), ["DeleteHere a.md"]);
        assert_eq!(steps(&b, &[], &b), ["DeleteThere a.md"]);
        assert_eq!(steps(&[], &b, &[]), ["Push a.md"]);
        assert_eq!(steps(&[], &[], &b), ["Pull a.md"]);
        // The same edit on both sides, or deleted on both.
        assert!(steps(&b, &[("a.md", "2")], &[("a.md", "2")]).is_empty());
        assert!(steps(&b, &[], &[]).is_empty());
    }

    #[test]
    fn both_changed_keeps_both() {
        let b = [("N.tansu/meta.json", "1"), ("N.tansu/notebook.md", "1")];
        let h = [("N.tansu/meta.json", "2"), ("N.tansu/notebook.md", "2")];
        let t = [("N.tansu/meta.json", "3"), ("N.tansu/notebook.md", "3")];
        assert_eq!(
            steps(&b, &h, &t),
            [
                "Pull N.tansu/meta.json",
                "Pull N.tansu/notebook.md",
                "Both N.tansu"
            ]
        );
        // Never synced before, and different: the same.
        assert_eq!(
            steps(&[], &[("a.md", "1")], &[("a.md", "2")]),
            ["Pull a.md", "Both a.md"]
        );
        // Only the details differ: no copy needed.
        let t = [("N.tansu/meta.json", "3"), ("N.tansu/notebook.md", "1")];
        assert_eq!(
            steps(&b, &h, &t),
            ["Newest N.tansu/meta.json", "Push N.tansu/notebook.md"]
        );
    }

    #[test]
    fn an_edit_beats_a_deletion_and_brings_the_whole_notebook_back() {
        let b = [("N.tansu/assets/x.png", "1"), ("N.tansu/notebook.md", "1")];
        let edited = [("N.tansu/assets/x.png", "1"), ("N.tansu/notebook.md", "2")];
        assert_eq!(
            steps(&b, &[], &edited),
            ["Pull N.tansu/assets/x.png", "Pull N.tansu/notebook.md"]
        );
        assert_eq!(
            steps(&b, &edited, &[]),
            ["Push N.tansu/assets/x.png", "Push N.tansu/notebook.md"]
        );
        // Not edited: the deletion stands.
        assert_eq!(
            steps(&b, &b, &[]),
            [
                "DeleteHere N.tansu/assets/x.png",
                "DeleteHere N.tansu/notebook.md"
            ]
        );
    }

    #[test]
    fn app_files_have_their_own_rules() {
        let r = |p: &'static str| steps(&[(p, "1")], &[(p, "2")], &[(p, "3")]);
        assert_eq!(r(".tansu/reviews.jsonl"), ["Join .tansu/reviews.jsonl"]);
        assert_eq!(r(".tansu/library.toml"), ["Pull .tansu/library.toml"]);
        assert_eq!(r("N.tansu/outputs/c.json"), ["Pull N.tansu/outputs/c.json"]);
        assert_eq!(
            r(".tansu/locked/A.tlock"),
            ["Pull .tansu/locked/A.tlock", "Both .tansu/locked/A.tlock"]
        );
        // An engine added or changed on the phone never reaches the computer.
        let e = ".tansu/engines/x.toml";
        assert_eq!(steps(&[], &[(e, "1")], &[]), [format!("DeleteHere {e}")]);
        assert_eq!(
            steps(&[(e, "1")], &[(e, "2")], &[(e, "1")]),
            [format!("Pull {e}")]
        );
    }

    #[test]
    fn unlocked_workspaces_are_left_alone() {
        let base = manifest(&[(".tansu/locked/P.tlock", "1")]);
        let here = side(&[(".tansu/locked/P.tlock", "1")]);
        let mut there = side(&[("P/a.md", "1")]);
        there.protected = vec!["P".into()];
        there.open = vec!["P".into()];
        assert_eq!(plan(&base, &here, &there), Plan::default());
    }

    #[test]
    fn asks_before_deleting_most_of_a_vault() {
        let names: Vec<String> = (0..30).map(|i| format!("{i:02}.md")).collect();
        let full: Vec<(&str, &str)> = names.iter().map(|n| (n.as_str(), "1")).collect();
        let check = |there: &[(&str, &str)]| {
            plan(&manifest(&full), &side(&full), &side(there)).wipes_out(30, there.len())
        };
        assert!(check(&[]));
        assert!(check(&full[..10]));
        assert!(!check(&full[..20]));
    }
}
