//! Strict loader for the six public, read-only Qingxiaoda Skills.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub const EXPECTED_PUBLIC_SKILLS: [&str; 6] = [
    "concept-map",
    "evidence-counter",
    "evidence-support",
    "literature-review",
    "peer-review",
    "research-proposal",
];

const ALLOWED_TOOLS: [&str; 2] = ["search_mcp_tools", "use_mcp_tool"];

#[derive(Debug, Clone)]
pub struct Skill {
    pub name: String,
    pub description: String,
    pub tags: Vec<String>,
    pub version: u32,
    pub allowed_tools: Vec<String>,
    pub body: String,
    pub dir: PathBuf,
}

#[derive(Debug, Default)]
pub struct SkillIndex {
    skills: Vec<Skill>,
}

impl SkillIndex {
    pub fn load_public(root: &Path) -> Result<Self, String> {
        if !root.is_dir() {
            return Err(format!(
                "public skills directory not found: {}",
                root.display()
            ));
        }
        let mut skills = Vec::new();
        for entry in std::fs::read_dir(root)
            .map_err(|error| format!("read public skills directory: {error}"))?
        {
            let entry = entry.map_err(|error| error.to_string())?;
            if entry
                .file_type()
                .map_err(|error| error.to_string())?
                .is_symlink()
            {
                return Err(format!(
                    "public skill catalog may not contain symlink {}",
                    entry.path().display()
                ));
            }
            let dir = entry.path();
            if !dir.is_dir() {
                continue;
            }
            let path = dir.join("SKILL.md");
            if !path.is_file() {
                return Err(format!(
                    "unexpected directory without SKILL.md: {}",
                    dir.display()
                ));
            }
            skills.push(parse_public_skill(&path)?);
        }
        skills.sort_by(|left, right| left.name.cmp(&right.name));
        let names: Vec<_> = skills.iter().map(|skill| skill.name.as_str()).collect();
        if names != EXPECTED_PUBLIC_SKILLS {
            return Err(format!(
                "public skill catalog must contain exactly {:?}; found {:?}",
                EXPECTED_PUBLIC_SKILLS, names
            ));
        }
        Ok(Self { skills })
    }

    pub fn all(&self) -> &[Skill] {
        &self.skills
    }

    pub fn get(&self, name: &str) -> Option<&Skill> {
        self.skills.iter().find(|skill| skill.name == name)
    }
}

fn parse_public_skill(path: &Path) -> Result<Skill, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("read {}: {error}", path.display()))?;
    let rest = text
        .strip_prefix("---")
        .ok_or_else(|| format!("{} has no frontmatter", path.display()))?;
    let end = rest
        .find("\n---")
        .ok_or_else(|| format!("{} has unclosed frontmatter", path.display()))?;
    let yaml = &rest[..end];
    let body = rest[end + 4..].trim().to_string();
    let dir = path.parent().unwrap_or(Path::new("")).to_path_buf();

    let value = |key: &str| -> Option<String> {
        yaml.lines().find_map(|line| {
            let (candidate, value) = line.split_once(':')?;
            (candidate.trim() == key).then(|| {
                value
                    .trim()
                    .trim_matches(|character| character == '"' || character == '\'')
                    .to_string()
            })
        })
    };
    let name = value("name").ok_or_else(|| format!("{} missing name", path.display()))?;
    let description =
        value("description").ok_or_else(|| format!("{} missing description", path.display()))?;
    let public = value("public").is_some_and(|value| value == "true");
    let version = value("version")
        .and_then(|value| value.parse::<u32>().ok())
        .filter(|version| *version > 0)
        .ok_or_else(|| format!("{} has invalid version", path.display()))?;
    let tags = parse_list(value("tags").as_deref().unwrap_or(""));
    let allowed_tools = parse_list(
        value("allowed_tools")
            .as_deref()
            .ok_or_else(|| format!("{} missing allowed_tools", path.display()))?,
    );

    if !public {
        return Err(format!("{} is not public", path.display()));
    }
    let folder = dir.file_name().and_then(|name| name.to_str()).unwrap_or("");
    if folder != name {
        return Err(format!("skill name {name:?} must match folder {folder:?}"));
    }
    let allowed: HashSet<_> = ALLOWED_TOOLS.into_iter().collect();
    if allowed_tools.len() != allowed.len()
        || allowed_tools
            .iter()
            .any(|tool| !allowed.contains(tool.as_str()))
    {
        return Err(format!(
            "{name} must allow exactly {:?}; found {:?}",
            ALLOWED_TOOLS, allowed_tools
        ));
    }
    for forbidden in ["scripts", "kernel.py"] {
        if dir.join(forbidden).exists() {
            return Err(format!("{name} contains forbidden resource {forbidden}"));
        }
    }
    if description.trim().is_empty() || body.trim().is_empty() {
        return Err(format!("{name} has empty public guidance"));
    }
    for entry in std::fs::read_dir(&dir).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        if entry.file_name() != "SKILL.md" {
            return Err(format!(
                "{name} contains unexpanded or executable sidecar {}",
                entry.path().display()
            ));
        }
    }
    let lower = body.to_ascii_lowercase();
    for forbidden in [
        "file://",
        "c:\\",
        "/home/",
        "/app/",
        "../",
        "```python",
        "```bash",
        "pip install",
        "npm install",
        "cargo install",
        "run_in_context",
    ] {
        if lower.contains(forbidden) {
            return Err(format!(
                "{name} contains forbidden public guidance: {forbidden}"
            ));
        }
    }
    for required in ["DOI", "PMID", "URL"] {
        if !body.contains(required) {
            return Err(format!("{name} is missing source rule marker {required}"));
        }
    }

    Ok(Skill {
        name,
        description,
        tags,
        version,
        allowed_tools,
        body,
        dir,
    })
}

fn parse_list(value: &str) -> Vec<String> {
    value
        .trim_matches(|character| character == '[' || character == ']')
        .split(',')
        .map(|item| item.trim().trim_matches('"').to_string())
        .filter(|item| !item.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_public_catalog_is_exact_and_safe() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills");
        let index = SkillIndex::load_public(&root).unwrap();
        assert_eq!(index.all().len(), 6);
        for skill in index.all() {
            assert!(skill.version > 0);
            assert_eq!(
                skill.allowed_tools,
                vec!["search_mcp_tools", "use_mcp_tool"]
            );
            assert!(!skill.body.contains("run_in_context"));
            assert!(!skill.body.contains("```python"));
            assert!(!skill.body.contains("```bash"));
        }
    }
}
