//! Excel marks a dynamic array anchor with a one-based cell metadata index.
//! The last saved extent can differ from the extent after the next calculation.
use super::*;

pub(super) fn dynamic_indices(data: &str) -> Result<HashSet<usize>> {
    let doc = Document::parse(data)?;
    let children = |name: &str| doc.root_element().children().find(|c| c.has_tag_name(name));
    let types = children("metadataTypes")
        .into_iter()
        .flat_map(|t| t.children())
        .filter(|t| t.has_tag_name("metadataType"))
        .enumerate()
        .filter_map(|(i, t)| (t.attribute("name") == Some("XLDAPR")).then_some(i + 1))
        .collect::<HashSet<_>>();
    let records = doc
        .root_element()
        .children()
        .filter(|n| n.has_tag_name("futureMetadata") && n.attribute("name") == Some("XLDAPR"))
        .flat_map(|n| n.children())
        .filter(|n| n.has_tag_name("bk"))
        .enumerate()
        .filter_map(|(i, block)| {
            block
                .descendants()
                .any(|e| {
                    e.has_tag_name("dynamicArrayProperties")
                        && matches!(e.attribute("fDynamic"), Some("1" | "true"))
                })
                .then_some(i)
        })
        .collect::<HashSet<_>>();
    let mut result = HashSet::new();
    if let Some(cells) = children("cellMetadata") {
        for (i, bk) in cells
            .children()
            .filter(|n| n.has_tag_name("bk"))
            .enumerate()
        {
            for rc in bk.children().filter(|n| n.has_tag_name("rc")) {
                let t = rc
                    .attribute("t")
                    .context("Cell metadata type")?
                    .parse::<usize>()?;
                let v = rc
                    .attribute("v")
                    .context("Cell metadata index")?
                    .parse::<usize>()?;
                if types.contains(&t) && records.contains(&v) {
                    result.insert(i + 1);
                }
            }
        }
    }
    Ok(result)
}
