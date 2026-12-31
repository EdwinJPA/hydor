//! Decides what to do with the entries of one array, which have no name: a hash identifies them.
//!
//! The rows are the ones of `docs/specs/lock-and-state.md`.

use serde_json::Value;

use crate::id::{ContentHash, ResourceId};
use crate::json;
use crate::state::{JsonRecord, Origin};

/// What a pack wants in the array.
pub(crate) struct Wanted<'a> {
    pub(crate) resource: &'a ResourceId,
    pub(crate) value: &'a Value,
}

/// What happens to a wanted entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Fate {
    /// Rows A3 and A6: it is there. The origin says who wrote it.
    Keep(Origin),
    /// Row A1: it is there and Hydor did not know it.
    Adopt,
    /// Rows A2 and A4: it is missing.
    Create,
    /// Row A5: an old version is at this position.
    Replace(usize, ContentHash, Origin),
    /// Row A7: it is there, and an old version too, at this position.
    Swap(usize, ContentHash),
    /// Row A8: it is missing, and one of the entries without owner could be it.
    Missing,
}

/// Every decision about one array.
pub(crate) struct Decision<'a> {
    /// Each wanted entry, in the same order.
    pub(crate) wanted: Vec<Fate>,
    /// Rows A9 to A11: records that nobody wants, with the position of their entry if it is there.
    pub(crate) released: Vec<(&'a JsonRecord, Option<usize>)>,
    /// Entries that are not of Hydor.
    pub(crate) unowned: Vec<&'a Value>,
}

/// Compares the three sides of one array. An entry that has something of the user inside, such as a
/// comment, counts as edited unless it is as it should be.
pub(crate) fn decide<'a>(
    wanted: &[Wanted<'_>],
    records: &[&'a JsonRecord],
    entries: &'a [Value],
    has_more: &dyn Fn(usize) -> bool,
) -> Decision<'a> {
    let hashes: Vec<ContentHash> = entries.iter().map(json::hash).collect();
    let values: Vec<ContentHash> = wanted.iter().map(|one| json::hash(one.value)).collect();
    let is_edited = |index: usize| has_more(index) && !values.contains(&hashes[index]);
    let mut is_free = vec![true; entries.len()];
    let mut take = |hash: &ContentHash| {
        let mut positions = hashes.iter().enumerate();
        let found = positions
            .find(|(index, found)| is_free[*index] && *found == hash && !is_edited(*index));
        found.map(|(index, _)| {
            is_free[index] = false;
            index
        })
    };
    let places: Vec<Option<usize>> = records.iter().map(|record| take(&record.hash)).collect();
    let pairs = pair(wanted, &values, records);

    let mut fates = Vec::new();
    for (index, value) in values.iter().enumerate() {
        let known = pairs[index].map(|pair| (records[pair], places[pair]));
        fates.push(match known {
            Some((record, Some(_))) if record.hash == *value => Fate::Keep(record.origin),
            _ => match (take(value), known) {
                (Some(_), None) => Fate::Adopt,
                (Some(_), Some((_, None))) => Fate::Keep(Origin::Adopted),
                (Some(_), Some((record, Some(place)))) => Fate::Swap(place, record.hash),
                (None, Some((record, Some(place)))) => {
                    Fate::Replace(place, record.hash, record.origin)
                }
                (None, Some((_, None))) => Fate::Missing,
                (None, None) => Fate::Create,
            },
        });
    }
    let unowned = entries.iter().zip(is_free).filter(|(_, is_free)| *is_free);
    let unowned: Vec<&Value> = unowned.map(|(value, _)| value).collect();
    if unowned.is_empty() {
        let missing = fates.iter_mut().filter(|fate| **fate == Fate::Missing);
        missing.for_each(|fate| *fate = Fate::Create);
    }
    let released = records.iter().enumerate();
    let released = released.filter(|(index, _)| !pairs.contains(&Some(*index)));
    Decision {
        wanted: fates,
        released: released
            .map(|(index, record)| (*record, places[index]))
            .collect(),
        unowned,
    }
}

/// Position of the record of each wanted entry: the one of its resource or, if it has none, one
/// with the same content that nobody else wants.
fn pair(
    wanted: &[Wanted<'_>],
    values: &[ContentHash],
    records: &[&JsonRecord],
) -> Vec<Option<usize>> {
    let mut pairs = vec![None; wanted.len()];
    let mut find = |index: usize, is_same: &dyn Fn(&JsonRecord) -> bool| {
        if pairs[index].is_none() {
            let mut positions = (0..records.len()).filter(|position| is_same(records[*position]));
            pairs[index] = positions.find(|position| !pairs.contains(&Some(*position)));
        }
    };
    for (index, one) in wanted.iter().enumerate() {
        find(index, &|record| record.resource == *one.resource);
    }
    for (index, value) in values.iter().enumerate() {
        find(index, &|record| record.hash == *value);
    }
    pairs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::RelPath;
    use crate::json::JsonPointer;
    use serde_json::json;

    fn id(name: &str) -> ResourceId {
        ResourceId::parse(&format!("p:hook/{name}")).unwrap()
    }

    fn hash(text: &str) -> ContentHash {
        json::hash(&json!(text))
    }

    fn record(owner: &str, text: &str, origin: Origin) -> JsonRecord {
        JsonRecord {
            file: RelPath::parse("s.json").unwrap(),
            pointer: JsonPointer::new(["a"]),
            hash: hash(text),
            resource: id(owner),
            origin,
        }
    }

    /// Fates, what is released as `text@position` and what is not of Hydor.
    type Found = (Vec<Fate>, Vec<String>, Vec<String>);

    /// An entry that ends in `*` has a comment inside.
    fn run(wanted: &[(&str, &str)], records: &[JsonRecord], entries: &[&str]) -> Found {
        let has_more = |index: usize| entries[index].ends_with('*');
        let values = entries.iter().map(|text| json!(text.trim_end_matches('*')));
        let values: Vec<Value> = values.collect();
        let owned: Vec<_> = wanted
            .iter()
            .map(|(owner, text)| (id(owner), json!(text)))
            .collect();
        let wanted = owned
            .iter()
            .map(|(resource, value)| Wanted { resource, value });
        let records: Vec<&JsonRecord> = records.iter().collect();
        let decision = decide(&wanted.collect::<Vec<_>>(), &records, &values, &has_more);
        let released = decision.released.iter().map(|(record, index)| {
            let index = index.map_or_else(|| "-".to_owned(), |index| index.to_string());
            format!("{}@{index}", record.resource.name)
        });
        let unowned = decision
            .unowned
            .iter()
            .map(|value| value.as_str().unwrap().to_owned());
        (decision.wanted, released.collect(), unowned.collect())
    }

    fn fate(records: &[JsonRecord], entries: &[&str]) -> Fate {
        let (mut fates, released, _) = run(&[("a", "D")], records, entries);
        assert_eq!(released, Vec::<String>::new());
        fates.remove(0)
    }

    const MINE: Origin = Origin::Created;
    const FOUND: Origin = Origin::Adopted;

    #[test]
    fn row_a01_adopts() {
        assert_eq!(fate(&[], &["x", "D"]), Fate::Adopt);
    }

    #[test]
    fn row_a02_creates() {
        assert_eq!(fate(&[], &[]), Fate::Create);
        assert_eq!(fate(&[], &["x"]), Fate::Create);
    }

    #[test]
    fn row_a03_keeps() {
        assert_eq!(
            fate(&[record("a", "D", MINE)], &["x", "D"]),
            Fate::Keep(MINE)
        );
        assert_eq!(fate(&[record("a", "D", FOUND)], &["D"]), Fate::Keep(FOUND));
    }

    #[test]
    fn row_a03_changes_owner() {
        assert_eq!(fate(&[record("b", "D", MINE)], &["D"]), Fate::Keep(MINE));
    }

    #[test]
    fn a_resource_keeps_its_own_record() {
        let records = [record("a", "S", MINE), record("b", "D", FOUND)];
        let (fates, released, _) = run(&[("a", "D"), ("b", "E")], &records, &["S", "D"]);
        let expected = [
            Fate::Replace(0, hash("S"), MINE),
            Fate::Replace(1, hash("D"), FOUND),
        ];
        assert_eq!((fates.as_slice(), released.len()), (expected.as_slice(), 0));
        let (fates, released, _) = run(&[("c", "D"), ("b", "E")], &records, &["S", "D"]);
        let expected = [Fate::Create, Fate::Replace(1, hash("D"), FOUND)];
        assert_eq!(
            (fates.as_slice(), released),
            (expected.as_slice(), vec!["a@0".to_owned()])
        );
    }

    #[test]
    fn row_a04_creates_again() {
        assert_eq!(fate(&[record("a", "D", MINE)], &[]), Fate::Create);
        assert_eq!(fate(&[record("a", "S", FOUND)], &[]), Fate::Create);
    }

    #[test]
    fn row_a05_replaces_in_place() {
        let expected = Fate::Replace(1, hash("S"), MINE);
        assert_eq!(fate(&[record("a", "S", MINE)], &["x", "S", "y"]), expected);
        let expected = Fate::Replace(0, hash("S"), FOUND);
        assert_eq!(fate(&[record("a", "S", FOUND)], &["S"]), expected);
    }

    #[test]
    fn row_a06_takes_what_is_there() {
        assert_eq!(
            fate(&[record("a", "S", MINE)], &["D", "x"]),
            Fate::Keep(FOUND)
        );
    }

    #[test]
    fn row_a07_removes_the_old_one() {
        let expected = Fate::Swap(1, hash("S"));
        assert_eq!(fate(&[record("a", "S", MINE)], &["D", "S"]), expected);
    }

    #[test]
    fn row_a08_could_be_edited() {
        assert_eq!(fate(&[record("a", "D", MINE)], &["x"]), Fate::Missing);
        assert_eq!(fate(&[record("a", "S", MINE)], &["x"]), Fate::Missing);
    }

    #[test]
    fn row_a08_does_not_blame_entries_of_hydor() {
        let records = [record("a", "D", MINE), record("b", "E", MINE)];
        let (fates, _, unowned) = run(&[("a", "D"), ("b", "E")], &records, &["E"]);
        assert_eq!(fates, [Fate::Create, Fate::Keep(MINE)]);
        assert_eq!(unowned, Vec::<String>::new());
        let (fates, _, _) = run(&[("a", "D"), ("b", "F")], &records[..1], &["F"]);
        assert_eq!(fates, [Fate::Create, Fate::Adopt]);
    }

    #[test]
    fn rows_a09_to_a11_release() {
        let records = [
            record("a", "S", MINE),
            record("b", "T", FOUND),
            record("c", "U", MINE),
        ];
        let (_, released, unowned) = run(&[], &records, &["x", "T", "S"]);
        assert_eq!(released, ["a@2", "b@1", "c@-"]);
        assert_eq!(unowned, ["x"]);
    }

    #[test]
    fn an_entry_with_a_comment_counts_as_edited() {
        assert_eq!(fate(&[record("a", "D", MINE)], &["D*"]), Fate::Keep(MINE));
        assert_eq!(fate(&[], &["D*"]), Fate::Adopt);
        assert_eq!(fate(&[record("a", "S", MINE)], &["S*"]), Fate::Missing);
        assert_eq!(
            fate(&[record("a", "S", MINE)], &["D", "S*"]),
            Fate::Keep(FOUND)
        );
        let (_, released, unowned) = run(&[], &[record("a", "S", MINE)], &["S*"]);
        assert_eq!(
            (released, unowned),
            (vec!["a@-".to_owned()], vec!["S".to_owned()])
        );
    }

    #[test]
    fn each_record_takes_one_entry() {
        let (_, released, unowned) = run(&[], &[record("a", "S", MINE)], &["S", "S"]);
        assert_eq!(
            (released, unowned),
            (vec!["a@0".to_owned()], vec!["S".to_owned()])
        );
        let twice = [record("a", "S", MINE), record("b", "S", MINE)];
        let (_, released, unowned) = run(&[], &twice, &["S", "S"]);
        assert_eq!((released.len(), unowned.len()), (2, 0));
        assert_eq!(released, ["a@0", "b@1"]);
    }
}
