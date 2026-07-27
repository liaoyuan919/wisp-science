//! SKILL.md discovery + the `use_skill` tool.

pub mod index;
pub mod tool;

pub use index::{Skill, SkillIndex, EXPECTED_PUBLIC_SKILLS};
pub use tool::{render_skill, SearchSkillsTool, UseSkillTool};
