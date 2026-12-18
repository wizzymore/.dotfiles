# Upstream source

Imported from the Hermes Agent bundled GitHub skill.

- Repository: https://github.com/NousResearch/hermes-agent
- Source path: `skills/software-development/github/`
- Upstream commit: `0e427d788d253630d38a3a51cd76849e73cd6925`
- Documentation: https://hermes-agent.nousresearch.com/docs/user-guide/skills/bundled/software-development/software-development-github
- License declared by upstream: MIT

The skill definition and its `references/`, `scripts/`, and `templates/` were copied from that commit.

## Local changes

- Helper script paths point at `$HOME/.claude/skills/github/scripts/`, where `dotconfig.ron` links this skill for Claude Code, instead of the upstream install location.
