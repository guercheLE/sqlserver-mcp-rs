//! MCP Skills extension (SEP-2640) catalog. Hand-authored (not
//! mcpify-generated, like `src/prompts/`): exposes the same guided
//! workflows as `src/prompts/content/*.md` through `skills/list`,
//! `skills/get`, and `resources/read`, so a Claude client loads one
//! automatically when relevant instead of needing an explicit
//! `prompts/list`/`prompts/get` round trip. The MCP prompts stay in
//! place for clients that don't speak Skills.
//!
//! `rmcp::handler::server::skill_catalog::SkillCatalog` only loads from a
//! real directory (`SkillCatalog::from_dir`), but this binary must stay
//! self-contained for `cargo install`/Docker — there's no directory to
//! ship alongside it. `build_skill_catalog` works around that by writing
//! each skill's `SKILL.md` (frontmatter generated here + the same
//! `include_str!` body each prompt already uses) into a fresh temporary
//! directory, loading the catalog from it, then letting the temp
//! directory drop immediately: `SkillCatalog`'s snapshot holds every
//! file's bytes in memory once loaded, so nothing on disk is needed
//! afterward.

use std::sync::Arc;

use rmcp::handler::server::skill_catalog::{SkillCatalog, SkillCatalogError};

struct SkillSpec {
    /// Directory name under the catalog root; also the skill's slug.
    slug: &'static str,
    /// Frontmatter `name:` — matches the MCP prompt of the same workflow.
    name: &'static str,
    /// Frontmatter `description:` — matches the MCP prompt's description.
    description: &'static str,
    /// The skill body — the same markdown a sibling MCP prompt serves.
    /// Unlike the prompt, this has no `render_context_header` prepended:
    /// that header is additive framing for dynamic prompt arguments, not
    /// load-bearing content, and a skill has no arguments to render.
    body: &'static str,
}

const SKILLS: &[SkillSpec] = &[
    SkillSpec {
        slug: "sqlserver",
        name: "sqlserver",
        description: "Start here. Presents the available SQL Server operational \
                       workflows and routes to the right guided sub-workflow based on \
                       the user's goal.",
        body: include_str!("../prompts/content/master.md"),
    },
    SkillSpec {
        slug: "sqlserver-sql-agent-jobs",
        name: "sqlserver-sql-agent-jobs",
        description: "Guided SQL Agent job setup: create a job, add one or more \
                       steps, attach a schedule, and start it — each step gated on \
                       the previous one being confirmed to exist, with cleanup \
                       guidance for test runs.",
        body: include_str!("../prompts/content/sql_agent_jobs.md"),
    },
    SkillSpec {
        slug: "sqlserver-schema-exploration",
        name: "sqlserver-schema-exploration",
        description: "Discover databases/schemas/tables/views/columns/types/triggers, \
                       either via `sys.*` catalog views or `INFORMATION_SCHEMA.*`.",
        body: include_str!("../prompts/content/schema_exploration.md"),
    },
    SkillSpec {
        slug: "sqlserver-indexes-constraints",
        name: "sqlserver-indexes-constraints",
        description: "Inspect indexes, index columns, foreign keys, and check \
                       constraints on a table; estimate compression savings.",
        body: include_str!("../prompts/content/indexes_constraints.md"),
    },
    SkillSpec {
        slug: "sqlserver-security-provisioning",
        name: "sqlserver-security-provisioning",
        description: "Guided login/user/role provisioning, including the \
                       built-in-vs-custom-role fork and the new-login-vs-existing-login fork.",
        body: include_str!("../prompts/content/security_provisioning.md"),
    },
    SkillSpec {
        slug: "sqlserver-server-administration",
        name: "sqlserver-server-administration",
        description: "Server/database config, renaming objects, disk-space usage, \
                       dependency lookup, bulk per-table/per-db operations, linked servers.",
        body: include_str!("../prompts/content/server_administration.md"),
    },
    SkillSpec {
        slug: "sqlserver-performance-diagnostics",
        name: "sqlserver-performance-diagnostics",
        description: "Thin pointer to the right read-only signal (wait stats, query plans, \
                       transactions, resource governor, I/O, In-Memory OLTP/columnstore \
                       health, OS-level pressure).",
        body: include_str!("../prompts/content/performance_diagnostics.md"),
    },
    SkillSpec {
        slug: "sqlserver-blocking-and-locks",
        name: "sqlserver-blocking-and-locks",
        description: "Diagnose a blocking chain down to its head blocker and last \
                       statement, then — only with explicit user confirmation — \
                       terminate the blocking session and verify the chain cleared.",
        body: include_str!("../prompts/content/blocking_and_locks.md"),
    },
    SkillSpec {
        slug: "sqlserver-index-tuning-recommendations",
        name: "sqlserver-index-tuning-recommendations",
        description: "Find missing-index candidates ranked by estimated improvement, \
                       cross-check for overlap with existing indexes, and — only with \
                       explicit user confirmation — create and verify the index.",
        body: include_str!("../prompts/content/index_tuning_recommendations.md"),
    },
];

/// Escapes a frontmatter scalar value for a YAML double-quoted string:
/// every skill description here is a fixed, hand-written literal (no user
/// input ever reaches this), but kept defensive since a raw `"` or `\`
/// landing unescaped in generated YAML would otherwise corrupt it.
fn yaml_double_quoted(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len() + 2);
    escaped.push('"');
    for ch in value.chars() {
        match ch {
            '"' => escaped.push_str("\\\""),
            '\\' => escaped.push_str("\\\\"),
            _ => escaped.push(ch),
        }
    }
    escaped.push('"');
    escaped
}

/// Builds the skill catalog served by `skills/list`/`skills/get` and
/// `resources/read`. Synchronous, blocking I/O against a short-lived
/// temp directory — acceptable here (nine small markdown files, done
/// once at server startup), unlike the general warning on
/// `SkillCatalog::from_dir` about large skill trees from async code.
pub fn build_skill_catalog() -> anyhow::Result<Arc<SkillCatalog>> {
    let root = tempfile::Builder::new()
        .prefix("sqlserver-mcp-skills-")
        .tempdir()?;

    for skill in SKILLS {
        let skill_dir = root.path().join(skill.slug);
        std::fs::create_dir_all(&skill_dir)?;
        let frontmatter = format!(
            "---\nname: {}\ndescription: {}\n---\n\n",
            yaml_double_quoted(skill.name),
            yaml_double_quoted(skill.description),
        );
        std::fs::write(skill_dir.join("SKILL.md"), frontmatter + skill.body)?;
    }

    // `SkillCatalog::from_dir` loads every file's bytes into its own
    // in-memory snapshot before returning, so `root` (and its on-disk
    // files) can be dropped/cleaned up immediately afterward.
    let catalog = SkillCatalog::from_dir(root.path()).map_err(|err: SkillCatalogError| {
        anyhow::anyhow!("failed to build the MCP skill catalog: {err}")
    })?;
    Ok(Arc::new(catalog))
}
