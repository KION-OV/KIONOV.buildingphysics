//! Assets shared by the read-only project and drawing indexes.
use crate::store;
use anyhow::Result;
use std::path::Path;

pub(super) fn write_assets(root: &Path) -> Result<()> {
    let dir = root.join("Verzeichnis");
    std::fs::create_dir(&dir)?;
    macro_rules! copy {
        ($name:literal) => {
            store::write(
                &dir.join($name),
                include_bytes!(concat!("../../assets/", $name)),
            )?
        };
    }
    copy!("Logo.png");
    copy!("Inter-Regular.ttf");
    copy!("Inter-Lizenz.txt");
    copy!("Montserrat-SemiBold.ttf");
    copy!("Montserrat-Lizenz.txt");
    Ok(())
}

pub(super) fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

#[cfg(test)]
mod tests {
    #[test]
    fn supplied_text_never_creates_links() {
        assert_eq!(
            super::esc(r#"<a href="x" title='y'>A & B</a>"#),
            "&lt;a href=&quot;x&quot; title=&#39;y&#39;&gt;A &amp; B&lt;/a&gt;"
        );
    }
}
