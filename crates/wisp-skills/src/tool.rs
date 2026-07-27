//! Read-only discovery and loading tools for audited public Skills.

use crate::{Skill, SkillIndex};
use async_trait::async_trait;
use serde_json::json;
use std::sync::Arc;
use wisp_llm::ToolSchema;
use wisp_tools::{Tool, ToolEnv, ToolEvent, ToolResult};

pub struct SearchSkillsTool {
    skills: Arc<SkillIndex>,
}

pub struct UseSkillTool {
    skills: Arc<SkillIndex>,
}

pub fn render_skill(skill: &Skill) -> String {
    format!(
        "# Skill: {}\nVersion: {}\nAllowed tools: {}\n\n{}",
        skill.name,
        skill.version,
        skill.allowed_tools.join(", "),
        skill.body
    )
}

impl SearchSkillsTool {
    pub fn new(skills: Arc<SkillIndex>) -> Self {
        Self { skills }
    }

    fn search(&self, args: &serde_json::Value) -> ToolResult {
        let Some(query) = args
            .get("query")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|query| !query.is_empty())
        else {
            return ToolResult::fail("missing required argument 'query'");
        };
        let query = query.to_lowercase();
        let terms: Vec<_> = query.split_whitespace().collect();
        let mut matches = Vec::new();
        for skill in self.skills.all() {
            let haystack = format!(
                "{} {} {}",
                skill.name,
                skill.description,
                skill.tags.join(" ")
            )
            .to_lowercase();
            let score = if query == "*" {
                1
            } else {
                terms
                    .iter()
                    .filter(|term| haystack.contains(**term))
                    .count()
            };
            if score > 0 {
                matches.push((score, skill));
            }
        }
        matches.sort_by(|(left_score, left), (right_score, right)| {
            right_score
                .cmp(left_score)
                .then_with(|| left.name.cmp(&right.name))
        });
        ToolResult::ok(
            serde_json::to_string_pretty(&json!({
                "results": matches.into_iter().map(|(_, skill)| json!({
                    "name": skill.name,
                    "description": skill.description,
                    "tags": skill.tags,
                })).collect::<Vec<_>>(),
                "total_skills": self.skills.all().len(),
                "next": "Call use_skill with the exact name of the best matching workflow.",
            }))
            .unwrap_or_default(),
        )
    }
}

#[async_trait]
impl Tool for SearchSkillsTool {
    fn name(&self) -> &str {
        "search_skills"
    }

    fn schema(&self) -> ToolSchema {
        ToolSchema::new(
            "search_skills",
            "Search the six audited read-only research workflows. Use for multi-step scientific tasks.",
            json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Task or workflow keywords; use '*' to browse" }
                },
                "required": ["query"]
            }),
        )
    }

    async fn run(&self, args: &serde_json::Value, _env: &dyn ToolEnv) -> ToolResult {
        self.search(args)
    }
}

impl UseSkillTool {
    pub fn new(skills: Arc<SkillIndex>) -> Self {
        Self { skills }
    }
}

#[async_trait]
impl Tool for UseSkillTool {
    fn name(&self) -> &str {
        "use_skill"
    }

    fn schema(&self) -> ToolSchema {
        ToolSchema::new(
            "use_skill",
            "Load one audited read-only research workflow.",
            json!({
                "type": "object",
                "properties": { "name": { "type": "string" } },
                "required": ["name"]
            }),
        )
    }

    async fn run(&self, args: &serde_json::Value, env: &dyn ToolEnv) -> ToolResult {
        let Some(name) = args.get("name").and_then(serde_json::Value::as_str) else {
            return ToolResult::fail("missing required argument 'name'");
        };
        let Some(skill) = self.skills.get(name) else {
            return ToolResult::fail(format!("skill '{name}' not found"));
        };
        env.emit(ToolEvent::Invocation {
            category: "skill",
            name: name.to_string(),
        })
        .await;
        ToolResult::ok(render_skill(skill))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    use std::path::Path;

    #[test]
    fn rendered_skill_exposes_only_read_only_tools() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills");
        let index = SkillIndex::load_public(&root).unwrap();
        let rendered = render_skill(index.get("literature-review").unwrap());
        assert!(rendered.contains("search_mcp_tools, use_mcp_tool"));
        assert!(rendered.contains("引用门禁"));
        assert!(rendered.contains("至少两个不同文献数据库"));
        assert!(rendered.contains("PMID"));
        assert!(!rendered.contains("shell"));
    }

    #[test]
    fn routing_keywords_select_each_public_skill() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills");
        let index = Arc::new(SkillIndex::load_public(&root).unwrap());
        let tool = SearchSkillsTool::new(index);
        for (query, expected) in [
            ("literature", "literature-review"),
            ("支持证据", "evidence-support"),
            ("反证", "evidence-counter"),
            ("概念图", "concept-map"),
            ("研究方案", "research-proposal"),
            ("同行评审", "peer-review"),
        ] {
            let result = tool.search(&json!({"query": query}));
            assert!(result.success, "{query}: {}", result.content);
            let value: Value = serde_json::from_str(&result.content).unwrap();
            assert_eq!(value["results"][0]["name"], expected, "query={query}");
        }
    }
}
