use crate::LayoutError;

#[derive(Debug, PartialEq, Eq)]
pub struct Source {
    pub name: String,
    pub purpose: String,
    pub version: String,
    pub url: String,
    pub attribution: String,
    pub license: String,
    pub license_url: String,
    pub revisions: Vec<String>,
}

impl Source {
    pub(crate) fn read(bytes: &[u8]) -> Result<Vec<Self>, LayoutError> {
        if bytes.is_empty() {
            return Ok(Vec::new());
        }
        let text = str::from_utf8(bytes).map_err(|_| LayoutError::InvalidSources)?;
        let mut sources = Vec::new();
        for row in text.split('\n') {
            let mut fields = row.split('\t');
            let mut next = || {
                fields
                    .next()
                    .map(String::from)
                    .ok_or(LayoutError::InvalidSources)
            };
            let source = Self {
                name: next()?,
                purpose: next()?,
                version: next()?,
                url: next()?,
                attribution: next()?,
                license: next()?,
                license_url: next()?,
                revisions: fields.map(String::from).collect(),
            };
            source.validate()?;
            sources.push(source);
        }
        Ok(sources)
    }

    #[cfg(feature = "writer")]
    pub(crate) fn encode(sources: &[Self]) -> Result<String, LayoutError> {
        let mut text = String::new();
        for source in sources {
            source.validate()?;
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(&source.fields().join("\t"));
            for revision in &source.revisions {
                text.push('\t');
                text.push_str(revision);
            }
        }
        Ok(text)
    }

    fn fields(&self) -> [&str; 7] {
        [
            &self.name,
            &self.purpose,
            &self.version,
            &self.url,
            &self.attribution,
            &self.license,
            &self.license_url,
        ]
    }

    fn validate(&self) -> Result<(), LayoutError> {
        for field in self.fields() {
            if field.trim().is_empty() || field.contains(char::is_control) {
                return Err(LayoutError::InvalidSources);
            }
        }
        for url in [&self.url, &self.license_url]
            .into_iter()
            .chain(&self.revisions)
        {
            let address = url
                .strip_prefix("https://")
                .ok_or(LayoutError::InvalidSources)?;
            let host = address.split(['/', '?', '#']).next().unwrap_or_default();
            if host.is_empty()
                || host.contains('@')
                || address.contains('\\')
                || address.contains(char::is_whitespace)
                || address.contains(char::is_control)
            {
                return Err(LayoutError::InvalidSources);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_fields_are_missing_or_links_are_unsafe_then_decoding_should_fail() {
        for row in [
            "name\tpurpose\tversion\thttps://example.org\tcredit\tlicense",
            "name\t \tversion\thttps://example.org\tcredit\tlicense\thttps://example.org",
            "name\tpurpose\tversion\tjavascript:alert(1)\tcredit\tlicense\thttps://example.org",
            "name\tpurpose\tversion\thttps://example.org\tcredit\tlicense\thttps://example.org\tinvalid",
        ] {
            let result = Source::read(row.as_bytes());

            assert_eq!(result, Err(LayoutError::InvalidSources));
        }
    }
}
